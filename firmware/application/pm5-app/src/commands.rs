//! Host command dispatch and response handling.

use pm5_platform_api::Platform;
use pm5_protocol::{
    Command, Dispatch, Frame, dispatch, encode_felica_emulate, encode_felica_poll,
    encode_fpga_info, encode_fpga_ssc,
};

use crate::felica;

/// The transport a request arrived on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Link {
    /// USB CDC.
    Usb,
    /// BWM forwarded traffic over BLE or WiFi.
    Bwm,
}

fn write_frame<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    frame: &Frame,
) {
    if let Ok(len) = frame.encode(output) {
        match link {
            Link::Usb => {
                let _ = services.write(&output[..len]);
            }
            Link::Bwm => services.bwm_write(&output[..len]),
        }
    }
}

fn reply<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    command: Command,
    sequence: u8,
    payload: &[u8],
) {
    if let Ok(frame) = Frame::response(command, sequence, payload) {
        write_frame(services, link, output, &frame);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn handle<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    raw: &mut [u8; 16384],
    profile: &mut pm5_felica::CardProfile,
    profile_rx_total: &mut usize,
    profile_rx_filled: &mut usize,
    frame: &Frame,
) {
    match dispatch(frame) {
        Dispatch::Reply(response) => {
            write_frame(services, link, output, &response);
        }
        Dispatch::ReplyThenReboot(response) => {
            write_frame(services, link, output, &response);
            services.reboot_to_bootloader();
        }
        Dispatch::ReplyThenPowerOff(response) => {
            write_frame(services, link, output, &response);
            services.delay_ms(100);
            services.power_off();
        }
        Dispatch::FpgaInfo { sequence } => {
            let payload = match services.fpga_info() {
                Some(info) => encode_fpga_info(info.idcode, info.usercode, info.status),
                None => encode_fpga_info(0, 0, 0xffff_ffff),
            };
            reply(services, link, output, Command::FpgaInfo, sequence, &payload);
        }
        Dispatch::FpgaSscTest { sequence, mode } => {
            let payload = match services.ssc_test(mode) {
                Some(capture) => {
                    encode_fpga_ssc(capture.captured, capture.remaining, &capture.sample)
                }
                None => encode_fpga_ssc(0, 0, &[0xff; 32]),
            };
            reply(
                services,
                link,
                output,
                Command::FpgaSscTest,
                sequence,
                &payload,
            );
        }
        Dispatch::FelicaPoll {
            sequence,
            system_code,
        } => {
            let result = felica::poll(services, system_code, raw);
            let payload = encode_felica_poll(
                result.status,
                result.state,
                result.len,
                result.crc_ok,
                result.raw_len,
                &result.raw,
                &result.idm,
                &result.pmm,
            );
            reply(
                services,
                link,
                output,
                Command::FelicaPoll,
                sequence,
                &payload,
            );
        }
        Dispatch::FelicaEmulate {
            sequence,
            seconds,
            slot_offset,
        } => {
            let (requests, responses) = felica::run_emulate(services, profile, seconds, slot_offset);
            let payload = encode_felica_emulate(requests, responses);
            reply(
                services,
                link,
                output,
                Command::FelicaEmulate,
                sequence,
                &payload,
            );
        }
        Dispatch::GetProfile { sequence, offset } => {
            *profile_rx_total = 0;
            *profile_rx_filled = 0;
            let total = match pm5_felica::encode_stored(profile, raw) {
                Ok(len) => len,
                Err(_) => 0,
            };
            let offset = offset as usize;
            let mut payload = [0u8; 512];
            let total_u16 = total.min(u16::MAX as usize) as u16;
            payload[0..2].copy_from_slice(&total_u16.to_le_bytes());
            let off_u16 = offset.min(u16::MAX as usize) as u16;
            payload[2..4].copy_from_slice(&off_u16.to_le_bytes());
            let available = total.saturating_sub(offset);
            let chunk = available.min(payload.len() - 4);
            if chunk > 0 && offset + chunk <= raw.len() {
                payload[4..4 + chunk].copy_from_slice(&raw[offset..offset + chunk]);
            }
            reply(
                services,
                link,
                output,
                Command::GetProfile,
                sequence,
                &payload[..4 + chunk],
            );
        }
        Dispatch::SetProfile {
            sequence,
            total,
            offset,
        } => {
            let status = handle_set_profile(
                services,
                raw,
                profile,
                profile_rx_total,
                profile_rx_filled,
                frame,
                total as usize,
                offset as usize,
            );
            reply(
                services,
                link,
                output,
                Command::SetProfile,
                sequence,
                &[status],
            );
        }
        Dispatch::FpgaSetPwm { sequence, duty } => {
            let ok = services.set_pwm(duty) as u8;
            reply(services, link, output, Command::FpgaSetPwm, sequence, &[ok]);
        }
        Dispatch::BwmStatus { sequence } => {
            let mut payload = [0u8; 6];
            payload[0] = services.bwm_available() as u8;
            payload[1] = services.bwm_connected() as u8;
            payload[2..6].copy_from_slice(&services.bwm_baud().to_le_bytes());
            reply(
                services,
                link,
                output,
                Command::BwmStatus,
                sequence,
                &payload,
            );
        }
        Dispatch::BatteryStatus { sequence } => {
            let status = services.battery_status();
            let mut payload = [0u8; 20];
            payload[0] = status.flags;
            payload[1] = status.charge_status;
            payload[2] = status.charger_fault;
            payload[3] = status.health_pct;
            payload[4] = status.sysstat;
            payload[5] = status.gauge_stage;
            payload[6..8].copy_from_slice(&status.soc_pct.to_le_bytes());
            payload[8..10].copy_from_slice(&status.voltage_mv.to_le_bytes());
            payload[10..12].copy_from_slice(&status.current_ma.to_le_bytes());
            payload[12..14].copy_from_slice(&status.remaining_mah.to_le_bytes());
            payload[14..16].copy_from_slice(&status.full_charge_mah.to_le_bytes());
            payload[16..18].copy_from_slice(&status.temp_c10.to_le_bytes());
            payload[18..20].copy_from_slice(&status.vchg_mv.to_le_bytes());
            reply(
                services,
                link,
                output,
                Command::BatteryStatus,
                sequence,
                &payload,
            );
        }
        Dispatch::Ignore => {}
    }
}

fn handle_set_profile<P: Platform>(
    services: &mut P,
    raw: &mut [u8; 16384],
    profile: &mut pm5_felica::CardProfile,
    profile_rx_total: &mut usize,
    profile_rx_filled: &mut usize,
    frame: &Frame,
    total: usize,
    offset: usize,
) -> u8 {
    const STATUS_ACCEPTED: u8 = 0;
    const STATUS_STORED: u8 = 1;
    const STATUS_BAD_REQUEST: u8 = 2;
    const STATUS_INVALID_PROFILE: u8 = 3;
    const STATUS_FLASH_ERROR: u8 = 4;

    let payload = frame.payload();
    if payload.len() < 4 {
        return STATUS_BAD_REQUEST;
    }
    let data = &payload[4..];
    if total == 0 || total > raw.len() || total > services.profile_flash_size() {
        return STATUS_BAD_REQUEST;
    }
    if offset.checked_add(data.len()).is_none_or(|end| end > total) {
        return STATUS_BAD_REQUEST;
    }

    if offset == 0 || *profile_rx_total != total {
        *profile_rx_total = total;
        *profile_rx_filled = 0;
    }
    if offset != *profile_rx_filled {
        return STATUS_BAD_REQUEST;
    }

    raw[offset..offset + data.len()].copy_from_slice(data);
    *profile_rx_filled += data.len();

    if *profile_rx_filled < *profile_rx_total {
        return STATUS_ACCEPTED;
    }

    let total = *profile_rx_total;
    let decoded = match pm5_felica::decode_stored(&raw[..total]) {
        Ok(profile) => profile,
        Err(_) => {
            *profile_rx_total = 0;
            *profile_rx_filled = 0;
            return STATUS_INVALID_PROFILE;
        }
    };

    let ok = services.profile_flash_erase()
        && services.profile_flash_write(0, &raw[..total]);
    *profile_rx_total = 0;
    *profile_rx_filled = 0;
    if !ok {
        return STATUS_FLASH_ERROR;
    }
    *profile = decoded;
    STATUS_STORED
}
