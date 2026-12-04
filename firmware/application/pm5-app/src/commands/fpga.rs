use pm5_platform_api::Platform;
use pm5_protocol::{Command, encode_fpga_info, encode_fpga_ssc};

use super::{Link, reply};

pub(super) fn info<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    sequence: u8,
) {
    let payload = match services.fpga_info() {
        Some(info) => encode_fpga_info(info.idcode, info.usercode, info.status),
        None => encode_fpga_info(0, 0, 0xffff_ffff),
    };
    reply(
        services,
        link,
        output,
        Command::FpgaInfo,
        sequence,
        &payload,
    );
}

pub(super) fn ssc_test<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    sequence: u8,
    mode: u8,
) {
    let payload = match services.ssc_test(mode) {
        Some(capture) => encode_fpga_ssc(capture.captured, capture.remaining, &capture.sample),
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

pub(super) fn set_pwm<P: Platform>(
    services: &mut P,
    link: Link,
    output: &mut [u8; 1024],
    sequence: u8,
    duty: u16,
) {
    let ok = services.set_pwm(duty) as u8;
    reply(services, link, output, Command::FpgaSetPwm, sequence, &[ok]);
}
