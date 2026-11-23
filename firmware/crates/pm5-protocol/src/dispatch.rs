//! Command routing for the first USB/protocol milestone.

use crate::command::Command;
use crate::frame::Frame;
use crate::info::encode_info;

/// What the caller should do with the request.
// The response frame is 4 KiB by design; the firmware has no allocator, so
// boxing the large variant is not an option.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Dispatch {
    /// No response is defined for this command.
    Ignore,
    /// Encode and write this response.
    Reply(Frame),
    /// Encode and write this response, then reset into the bootrom.
    ReplyThenReboot(Frame),
}

/// Dispatches one request frame.
pub fn dispatch(request: &Frame) -> Dispatch {
    if Command::is_response(request.command) {
        return Dispatch::Ignore;
    }

    let Some(command) = Command::from_u8(request.command) else {
        return Dispatch::Ignore;
    };

    match command {
        Command::Ping => Dispatch::Reply(
            Frame::response(Command::Ping, request.sequence, &[])
                .expect("empty response always fits"),
        ),
        Command::GetInfo => {
            let mut payload = [0u8; 64];
            let len = encode_info(&mut payload).expect("info response always fits");
            Dispatch::Reply(
                Frame::response(Command::GetInfo, request.sequence, &payload[..len])
                    .expect("info response always fits"),
            )
        }
        Command::RebootBootloader => Dispatch::ReplyThenReboot(
            Frame::response(Command::RebootBootloader, request.sequence, &[])
                .expect("empty response always fits"),
        ),
        _ => Dispatch::Ignore,
    }
}

#[cfg(test)]
mod tests {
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
    fn unknown_and_response_commands_are_ignored() {
        assert!(matches!(
            dispatch(&Frame::new(0x7f, 1)),
            Dispatch::Ignore
        ));
        assert!(matches!(
            dispatch(&Frame::new(Command::Ping.response(), 2)),
            Dispatch::Ignore
        ));
        assert!(matches!(
            dispatch(&Frame::request(Command::FelicaPoll, 3, &[]).unwrap()),
            Dispatch::Ignore
        ));
    }
}
