//! Command routing.
//!
//! The dispatcher only decides which handler to call and which payload to
//! return. It does not touch hardware and does not parse protocol frames.

use super::command::Command;
use super::frame::Frame;
use super::payload::{
    FpgaInfo, SscSample, encode_fpga_info, encode_poll_diagnostics, encode_ssc_sample,
    poll_system_code,
};
use crate::felica;

/// Hardware operations needed by the command dispatcher.
///
/// The firmware implements this trait with the BSP. Keeping the trait here
/// lets the dispatcher be tested with fake handlers on the host.
pub trait Handlers {
    /// Reads the FPGA information.
    fn fpga_info(&mut self) -> FpgaInfo;
    /// Captures one SSC test buffer.
    fn fpga_ssc(&mut self, mode: u8) -> SscSample;
    /// Polls a FeliCa card.
    fn felica_poll(&mut self, system_code: u16) -> felica::PollDiagnostics;
}

/// What the caller should do with the request.
// The response frame is 4 KiB by design. The firmware has no allocator, so
// boxing the large variant is not an option.
#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
pub enum Dispatch {
    /// No response is defined for this command.
    Ignore,
    /// Encode and write this response.
    Reply(Frame),
    /// Encode and write this response, then reboot into the bootrom.
    ReplyThenReboot(Frame),
}

/// Capability JSON returned by `GET_INFO`.
pub const GET_INFO: &[u8] = br#"{"name":"pm5-abf","felica":false,"nfca":false,"nfcb":false}"#;

/// Dispatches one request frame.
pub fn dispatch(request: &Frame, handlers: &mut impl Handlers) -> Dispatch {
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
        Command::GetInfo => Dispatch::Reply(
            Frame::response(Command::GetInfo, request.sequence, GET_INFO)
                .expect("info response always fits"),
        ),
        Command::RebootBootloader => Dispatch::ReplyThenReboot(
            Frame::response(Command::RebootBootloader, request.sequence, &[])
                .expect("empty response always fits"),
        ),
        Command::FelicaPoll => {
            let diagnostics = handlers.felica_poll(poll_system_code(request.payload()));
            let encoded = encode_poll_diagnostics(&diagnostics);
            Dispatch::Reply(
                Frame::response(Command::FelicaPoll, request.sequence, &encoded)
                    .expect("poll response always fits"),
            )
        }
        Command::FpgaInfo => {
            let encoded = encode_fpga_info(&handlers.fpga_info());
            Dispatch::Reply(
                Frame::response(Command::FpgaInfo, request.sequence, &encoded)
                    .expect("fpga info response always fits"),
            )
        }
        Command::FpgaSscTest => {
            let mode = request.payload().first().copied().unwrap_or(0);
            let encoded = encode_ssc_sample(&handlers.fpga_ssc(mode));
            Dispatch::Reply(
                Frame::response(Command::FpgaSscTest, request.sequence, &encoded)
                    .expect("ssc response always fits"),
            )
        }
        Command::Iso14443aReqA | Command::Iso14443bReqB => Dispatch::Ignore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::felica::{PollDiagnostics, State};

    struct FakeHandlers {
        poll: PollDiagnostics,
        info: FpgaInfo,
        ssc: SscSample,
        last_system_code: Option<u16>,
        last_mode: Option<u8>,
    }

    impl FakeHandlers {
        fn new() -> Self {
            Self {
                poll: PollDiagnostics {
                    status: 0,
                    state: State::Full,
                    len: 22,
                    crc_ok: true,
                    raw_len: 16,
                    raw: [0xaa; 16],
                    idm: [0x01, 0x13, 0x03, 0x00, 0xe2, 0x23, 0x26, 0x03],
                    pmm: [0x03, 0x32, 0x42, 0x82, 0x82, 0x47, 0xaa, 0xff],
                },
                info: FpgaInfo {
                    idcode: 0x1100381b,
                    usercode: 0x00004e9b,
                    status: 0x0001f020,
                },
                ssc: SscSample {
                    captured: 4096,
                    remaining: 0,
                    sample: [0x5a; 32],
                },
                last_system_code: None,
                last_mode: None,
            }
        }
    }

    impl Handlers for FakeHandlers {
        fn fpga_info(&mut self) -> FpgaInfo {
            self.info
        }

        fn fpga_ssc(&mut self, mode: u8) -> SscSample {
            self.last_mode = Some(mode);
            self.ssc
        }

        fn felica_poll(&mut self, system_code: u16) -> PollDiagnostics {
            self.last_system_code = Some(system_code);
            self.poll
        }
    }

    #[test]
    fn dispatch_ping() {
        let request = Frame::request(Command::Ping, 9, &[]).unwrap();
        let mut handlers = FakeHandlers::new();
        match dispatch(&request, &mut handlers) {
            Dispatch::Reply(frame) => {
                assert_eq!(frame.command, Command::Ping.response());
                assert_eq!(frame.sequence, 9);
                assert!(frame.payload().is_empty());
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }
    }

    #[test]
    fn dispatch_felica_poll() {
        let request = Frame::request(Command::FelicaPoll, 10, &[0xff, 0xff]).unwrap();
        let mut handlers = FakeHandlers::new();
        let frame = match dispatch(&request, &mut handlers) {
            Dispatch::Reply(frame) => frame,
            other => panic!("unexpected dispatch: {other:?}"),
        };

        assert_eq!(handlers.last_system_code, Some(0xffff));
        assert_eq!(frame.command, Command::FelicaPoll.response());
        let payload = frame.payload();
        assert_eq!(payload.len(), 38);
        assert_eq!(payload[0], handlers.poll.status);
        assert_eq!(payload[1], handlers.poll.state as u8);
    }

    #[test]
    fn dispatch_reboot() {
        let request = Frame::request(Command::RebootBootloader, 11, &[]).unwrap();
        let mut handlers = FakeHandlers::new();
        match dispatch(&request, &mut handlers) {
            Dispatch::ReplyThenReboot(frame) => {
                assert_eq!(frame.command, Command::RebootBootloader.response());
            }
            other => panic!("unexpected dispatch: {other:?}"),
        }
    }

    #[test]
    fn dispatch_fpga_info() {
        let request = Frame::request(Command::FpgaInfo, 12, &[]).unwrap();
        let mut handlers = FakeHandlers::new();
        let frame = match dispatch(&request, &mut handlers) {
            Dispatch::Reply(frame) => frame,
            other => panic!("unexpected dispatch: {other:?}"),
        };

        assert_eq!(frame.payload().len(), 12);
    }

    #[test]
    fn dispatch_ssc() {
        let request = Frame::request(Command::FpgaSscTest, 13, &[2]).unwrap();
        let mut handlers = FakeHandlers::new();
        let frame = match dispatch(&request, &mut handlers) {
            Dispatch::Reply(frame) => frame,
            other => panic!("unexpected dispatch: {other:?}"),
        };

        assert_eq!(handlers.last_mode, Some(2));
        assert_eq!(frame.payload().len(), 36);
    }

    #[test]
    fn ignores_responses() {
        let request = Frame::new(Command::Ping.response(), 14);
        let mut handlers = FakeHandlers::new();
        assert!(matches!(
            dispatch(&request, &mut handlers),
            Dispatch::Ignore
        ));
    }
}
