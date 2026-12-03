//! Host command dispatch and response handling.

use pm5_platform_api::Platform;
use pm5_protocol::{
    Command, Dispatch, Frame, dispatch, encode_felica_emulate, encode_felica_poll,
    encode_felica_read, encode_fpga_info, encode_fpga_ssc,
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
    output: &mut [u8; 256],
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
    output: &mut [u8; 256],
    command: Command,
    sequence: u8,
    payload: &[u8],
) {
    if let Ok(frame) = Frame::response(command, sequence, payload) {
        write_frame(services, link, output, &frame);
    }
}

pub(crate) fn handle<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 256],
    raw: &mut [u8; 16384],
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
        Dispatch::FelicaRead {
            sequence,
            system_code,
            service_code,
            block_count,
            blocks,
        } => {
            let result = felica::read(
                services,
                system_code,
                service_code,
                &blocks[..block_count as usize],
                raw,
            );
            let payload = encode_felica_read(
                result.status,
                result.status_flag1,
                result.status_flag2,
                result.block_count,
                &result.blocks[..result.block_count as usize * 16],
            );
            let payload_len = 4 + result.block_count as usize * 16;
            reply(
                services,
                link,
                output,
                Command::FelicaRead,
                sequence,
                &payload[..payload_len],
            );
        }
        Dispatch::FelicaEmulate {
            sequence,
            seconds,
            slot_offset,
        } => {
            let (requests, responses) = felica::run_emulate(services, seconds, slot_offset);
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
