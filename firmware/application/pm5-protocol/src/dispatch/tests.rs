use super::*;
use crate::info::INFO_NAME;

#[test]
fn ping_replies_with_empty_payload() {
    let request = Frame::request(Command::Ping, 7, &[]).unwrap();
    match dispatch(&request) {
        Dispatch::Reply(response) => {
            assert_eq!(response.command, Command::Ping.response());
            assert_eq!(response.sequence, 7);
            assert!(response.payload().is_empty());
        }
        other => panic!("unexpected dispatch: {other:?}"),
    }
}

#[test]
fn get_info_replies_with_tlv() {
    let request = Frame::request(Command::GetInfo, 8, &[]).unwrap();
    let response = match dispatch(&request) {
        Dispatch::Reply(response) => response,
        other => panic!("unexpected dispatch: {other:?}"),
    };

    assert_eq!(response.command, Command::GetInfo.response());
    let payload = response.payload();
    assert_eq!(payload[0], 1);
    let name_len = payload[1] as usize;
    assert_eq!(&payload[2..2 + name_len], INFO_NAME);
    assert!(payload.len() > 2 + name_len);
}

#[test]
fn reboot_is_reply_then_reboot() {
    let request = Frame::request(Command::RebootBootloader, 9, &[]).unwrap();
    match dispatch(&request) {
        Dispatch::ReplyThenReboot(response) => {
            assert_eq!(response.command, Command::RebootBootloader.response());
        }
        other => panic!("unexpected dispatch: {other:?}"),
    }
}

#[test]
fn power_off_is_reply_then_power_off() {
    let request = Frame::request(Command::PowerOff, 15, &[]).unwrap();
    match dispatch(&request) {
        Dispatch::ReplyThenPowerOff(response) => {
            assert_eq!(response.command, Command::PowerOff.response());
            assert_eq!(response.sequence, 15);
            assert!(response.payload().is_empty());
        }
        other => panic!("unexpected dispatch: {other:?}"),
    }
}

#[test]
fn felica_emulate_clamps_the_seconds() {
    let request = Frame::request(Command::FelicaEmulate, 12, &[9, 0xfe, 0xff]).unwrap();
    match dispatch(&request) {
        Dispatch::FelicaEmulate {
            sequence,
            seconds,
            slot_offset,
        } => {
            assert_eq!(sequence, 12);
            assert_eq!(seconds, 5);
            assert_eq!(slot_offset, -2);
        }
        other => panic!("unexpected dispatch: {other:?}"),
    }
}

#[test]
fn fpga_set_pwm_parses_and_masks() {
    let request = Frame::request(Command::FpgaSetPwm, 14, &[0xff, 0x1f]).unwrap();
    match dispatch(&request) {
        Dispatch::FpgaSetPwm { sequence, duty } => {
            assert_eq!(sequence, 14);
            assert_eq!(duty, 0x0fff);
        }
        other => panic!("unexpected dispatch: {other:?}"),
    }
}

#[test]
fn unknown_and_response_commands_are_ignored() {
    assert!(matches!(dispatch(&Frame::new(0x7f, 1)), Dispatch::Ignore));
    assert!(matches!(
        dispatch(&Frame::new(Command::Ping.response(), 2)),
        Dispatch::Ignore
    ));
    assert!(matches!(
        dispatch(&Frame::request(Command::Iso14443bReqB, 3, &[]).unwrap()),
        Dispatch::Ignore
    ));
}

#[test]
fn fpga_info_is_an_action() {
    let request = Frame::request(Command::FpgaInfo, 10, &[]).unwrap();
    assert!(matches!(
        dispatch(&request),
        Dispatch::FpgaInfo { sequence: 10 }
    ));
}

#[test]
fn fpga_ssc_test_carries_the_mode() {
    let request = Frame::request(Command::FpgaSscTest, 11, &[2]).unwrap();
    assert!(matches!(
        dispatch(&request),
        Dispatch::FpgaSscTest {
            sequence: 11,
            mode: 2
        }
    ));

    let request = Frame::request(Command::FpgaSscTest, 12, &[]).unwrap();
    assert!(matches!(
        dispatch(&request),
        Dispatch::FpgaSscTest {
            sequence: 12,
            mode: 0
        }
    ));
}

#[test]
fn felica_poll_carries_the_system_code() {
    let request = Frame::request(Command::FelicaPoll, 13, &[0x34, 0x12]).unwrap();
    assert!(matches!(
        dispatch(&request),
        Dispatch::FelicaPoll {
            sequence: 13,
            system_code: 0x1234
        }
    ));

    let request = Frame::request(Command::FelicaPoll, 14, &[]).unwrap();
    assert!(matches!(
        dispatch(&request),
        Dispatch::FelicaPoll {
            sequence: 14,
            system_code: 0xffff
        }
    ));
}

#[test]
fn felica_read_parses_payload() {
    let request = Frame::request(
        Command::FelicaRead,
        20,
        &[0x34, 0x12, 0x0b, 0x00, 2, 0, 1],
    )
    .unwrap();
    match dispatch(&request) {
        Dispatch::FelicaRead {
            sequence,
            system_code,
            service_code,
            block_count,
            blocks,
        } => {
            assert_eq!(sequence, 20);
            assert_eq!(system_code, 0x1234);
            assert_eq!(service_code, 0x000b);
            assert_eq!(block_count, 2);
            assert_eq!(blocks[0], 0);
            assert_eq!(blocks[1], 1);
        }
        other => panic!("unexpected dispatch: {other:?}"),
    }

    let bad = Frame::request(Command::FelicaRead, 21, &[0x00, 0x00]).unwrap();
    assert!(matches!(dispatch(&bad), Dispatch::Ignore));
}

#[test]
fn get_profile_carries_offset() {
    let request = Frame::request(Command::GetProfile, 20, &[0x34, 0x12]).unwrap();
    assert!(matches!(
        dispatch(&request),
        Dispatch::GetProfile {
            sequence: 20,
            offset: 0x1234
        }
    ));
}

#[test]
fn set_profile_carries_total_and_offset() {
    let request = Frame::request(Command::SetProfile, 21, &[0x78, 0x56, 0x34, 0x12, 0xaa]).unwrap();
    assert!(matches!(
        dispatch(&request),
        Dispatch::SetProfile {
            sequence: 21,
            total: 0x5678,
            offset: 0x1234
        }
    ));
}
