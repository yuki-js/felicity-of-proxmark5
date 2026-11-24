//! Host command dispatch and response handling.

use pm5_hal::{Clock, Fpga, Power, Reboot, Usb};
use pm5_protocol::{
    Command, Dispatch, Frame, dispatch, encode_felica_emulate, encode_felica_poll,
    encode_fpga_info, encode_fpga_ssc,
};
use pm5_system::Services;

use crate::felica;

fn reply(
    services: &mut Services,
    output: &mut [u8; 256],
    command: Command,
    sequence: u8,
    payload: &[u8],
) {
    if let Ok(frame) = Frame::response(command, sequence, payload) {
        if let Ok(len) = frame.encode(output) {
            let _ = services.write(&output[..len]);
        }
    }
}

pub(crate) fn handle(
    services: &mut Services,
    output: &mut [u8; 256],
    raw: &mut [u8; 16384],
    frame: &Frame,
) {
    match dispatch(frame) {
        Dispatch::Reply(response) => {
            if let Ok(len) = response.encode(output) {
                let _ = services.write(&output[..len]);
            }
        }
        Dispatch::ReplyThenReboot(response) => {
            if let Ok(len) = response.encode(output) {
                let _ = services.write(&output[..len]);
            }
            services.reboot_to_bootloader();
        }
        Dispatch::ReplyThenPowerOff(response) => {
            if let Ok(len) = response.encode(output) {
                let _ = services.write(&output[..len]);
            }
            services.delay_ms(100);
            services.power_off();
        }
        Dispatch::FpgaInfo { sequence } => {
            let payload = match services.fpga_info() {
                Some(info) => encode_fpga_info(info.idcode, info.usercode, info.status),
                None => encode_fpga_info(0, 0, 0xffff_ffff),
            };
            reply(services, output, Command::FpgaInfo, sequence, &payload);
        }
        Dispatch::FpgaSscTest { sequence, mode } => {
            let payload = match services.ssc_test(mode) {
                Some(capture) => {
                    encode_fpga_ssc(capture.captured, capture.remaining, &capture.sample)
                }
                None => encode_fpga_ssc(0, 0, &[0xff; 32]),
            };
            reply(services, output, Command::FpgaSscTest, sequence, &payload);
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
            reply(services, output, Command::FelicaPoll, sequence, &payload);
        }
        Dispatch::FelicaEmulate {
            sequence,
            seconds,
            slot_offset,
        } => {
            let (requests, responses) = felica::run_emulate(services, seconds, slot_offset);
            let payload = encode_felica_emulate(requests, responses);
            reply(services, output, Command::FelicaEmulate, sequence, &payload);
        }
        Dispatch::FpgaSetPwm { sequence, duty } => {
            let ok = services.set_pwm(duty) as u8;
            reply(services, output, Command::FpgaSetPwm, sequence, &[ok]);
        }
        Dispatch::Ignore => {}
    }
}
