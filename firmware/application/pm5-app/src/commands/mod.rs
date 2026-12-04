//! Host command dispatch and response handling.

mod bwm;
mod felica;
mod fpga;
mod profile;

use pm5_platform_api::Platform;
use pm5_protocol::{Command, Dispatch, Frame, dispatch};

use crate::felica::Emulator;

/// The transport a request arrived on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Link {
    /// USB CDC.
    Usb,
    /// BWM forwarded traffic over BLE or WiFi.
    Bwm,
}

fn write_frame<P: Platform>(services: &mut P, link: Link, output: &mut [u8; 1024], frame: &Frame) {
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
    emulator: &mut Emulator,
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
            fpga::info(services, link, output, sequence);
        }
        Dispatch::FpgaSscTest { sequence, mode } => {
            fpga::ssc_test(services, link, output, sequence, mode);
        }
        Dispatch::FelicaPoll {
            sequence,
            system_code,
        } => {
            felica::poll(emulator, services, link, output, raw, sequence, system_code);
        }
        Dispatch::FelicaRead {
            sequence,
            system_code,
            service_code,
            block_count,
            blocks,
        } => {
            felica::read(
                emulator,
                services,
                link,
                output,
                raw,
                sequence,
                system_code,
                service_code,
                block_count,
                &blocks,
            );
        }
        Dispatch::FelicaEmulate {
            sequence,
            seconds,
            slot_offset,
        } => {
            felica::emulate(
                emulator,
                services,
                link,
                output,
                profile,
                sequence,
                seconds,
                slot_offset,
            );
        }
        Dispatch::GetProfile { sequence, offset } => {
            profile::get_profile(
                services,
                link,
                output,
                raw,
                profile,
                profile_rx_total,
                profile_rx_filled,
                sequence,
                offset,
            );
        }
        Dispatch::SetProfile {
            sequence,
            total,
            offset,
        } => {
            profile::set_profile(
                services,
                link,
                output,
                raw,
                profile,
                profile_rx_total,
                profile_rx_filled,
                sequence,
                total as usize,
                offset as usize,
                frame.payload(),
            );
        }
        Dispatch::FpgaSetPwm { sequence, duty } => {
            fpga::set_pwm(services, link, output, sequence, duty);
        }
        Dispatch::BwmStatus { sequence } => {
            bwm::bwm_status(services, link, output, sequence);
        }
        Dispatch::BatteryStatus { sequence } => {
            bwm::battery_status(services, link, output, sequence);
        }
        Dispatch::Ignore => {}
    }
}
