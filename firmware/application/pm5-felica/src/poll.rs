//! FeliCa Polling: request, response, and capture diagnostics.

mod diagnostics;
mod request;
mod response;

pub use diagnostics::{PollResult, RAW_DIAG_LEN, parse_poll};
pub use request::{
    PollRequest, parse_poll_request, poll_frame, poll_request, polling_system_matches,
};
pub use response::{
    POLL_RESPONSE_MAX, POLL_RESPONSE_MAX_FRAME, POLL_RESPONSE_PREAMBLE, POLL_RESPONSE_TRAILER,
    poll_response, target_response,
};

/// A FeliCa polling response is 22 bytes: sync 2, length 1, data 17, CRC 2.
pub const POLL_RESPONSE_LEN: usize = 22;
/// A polling frame is sync 2, length 1, command 1, data 4, CRC 2.
pub const POLL_FRAME_LEN: usize = 10;
/// The reader sends six preamble bytes, the polling frame, and two trailing
/// zero bytes.
pub const POLL_REQUEST_LEN: usize = 18;
