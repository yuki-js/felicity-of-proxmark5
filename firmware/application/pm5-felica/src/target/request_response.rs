//! Request Response command and response (U-MAN 4.4.4).

use super::profile::{TARGET_IDM, TARGET_MODE, idm_matches};
use crate::command::{CMD_REQUEST_RESPONSE, RES_REQUEST_RESPONSE};
use crate::frame::{MAX_FRAME, request_payload, target_frame};

/// Builds the response to a Request Response command (U-MAN 4.4.4).
///
/// Command packet: code `04h`, IDm (8 bytes). Response packet: code `05h`,
/// IDm (8), Mode (1). The profile keeps Mode at [`TARGET_MODE`] (Mode0).
pub fn request_response_response(request: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_RESPONSE)?;
    if payload.len() != 9 || !idm_matches(payload) {
        return None;
    }

    target_frame(&TARGET_IDM, RES_REQUEST_RESPONSE, &[TARGET_MODE])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::target_request;
    use crate::{TARGET_PREAMBLE, TARGET_TRAILER, crc16_xmodem};

    #[test]
    fn request_response_reports_mode_zero() {
        let request = target_request(CMD_REQUEST_RESPONSE, &TARGET_IDM);

        let (tx, len) = request_response_response(&request).expect("request response response");

        assert_eq!(len, TARGET_PREAMBLE + 15 + TARGET_TRAILER);
        assert_eq!(tx[TARGET_PREAMBLE + 2], 0x0b);
        assert_eq!(tx[TARGET_PREAMBLE + 3], RES_REQUEST_RESPONSE);
        assert_eq!(&tx[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 12], &TARGET_IDM);
        assert_eq!(tx[TARGET_PREAMBLE + 12], TARGET_MODE);
        assert_eq!(crc16_xmodem(&tx[8..8 + 13]), 0);
        assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
    }

    #[test]
    fn request_response_rejects_foreign_idm() {
        let mut idm = TARGET_IDM;
        idm[7] ^= 0xff;
        let request = target_request(CMD_REQUEST_RESPONSE, &idm);
        assert!(request_response_response(&request).is_none());
    }
}
