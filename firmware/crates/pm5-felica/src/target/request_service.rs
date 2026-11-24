//! Request Service command and response (U-MAN 4.4.3).

use super::profile::{
    TARGET_IDM, TARGET_NO_KEY_VERSION, TARGET_NODE_KEY_VERSION, TARGET_SERVICE_READ_ONLY,
    TARGET_SERVICE_READ_WRITE, idm_matches,
};
use crate::command::{CMD_REQUEST_SERVICE, RES_REQUEST_SERVICE};
use crate::frame::{MAX_FRAME, request_payload, target_frame};

/// Builds the response to a Request Service command (U-MAN 4.4.3).
///
/// Command packet: code `02h`, IDm (8 bytes), Number of Node (1), Node Code
/// List (2n, little endian). Response packet: code `03h`, IDm (8), Number of
/// Node (1), Node Key Version List (2n, little endian).
///
/// The response returns one key version per requested Node, in request order.
/// Existing services report [`TARGET_NODE_KEY_VERSION`]; unknown services
/// report `ffffh` (the manual's "Node does not exist" marker). The system code
/// `ffffh` asks for the System key version, which the profile also reports as
/// [`TARGET_NODE_KEY_VERSION`].
///
/// Returns `None` for a frame whose length, IDm, or Number of Node is invalid;
/// U-MAN 4.4.3 requires no response in those cases.
pub fn request_service_response(request: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_REQUEST_SERVICE)?;
    if payload.len() < 10 || !idm_matches(payload) {
        return None;
    }

    let node_count = payload[9] as usize;
    if node_count == 0 || node_count > 32 || payload.len() != 10 + 2 * node_count {
        return None;
    }

    let mut data = [0u8; 1 + 2 * 32];
    data[0] = node_count as u8;
    for (index, node) in payload[10..].as_chunks::<2>().0.iter().enumerate() {
        let node_code = u16::from_le_bytes(*node);
        let key_version = match node_code {
            TARGET_SERVICE_READ_ONLY | TARGET_SERVICE_READ_WRITE => TARGET_NODE_KEY_VERSION,
            TARGET_NO_KEY_VERSION => TARGET_NODE_KEY_VERSION,
            _ => TARGET_NO_KEY_VERSION,
        };
        data[1 + 2 * index..3 + 2 * index].copy_from_slice(&key_version.to_le_bytes());
    }

    target_frame(
        &TARGET_IDM,
        RES_REQUEST_SERVICE,
        &data[..1 + 2 * node_count],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{target_data, target_request};
    use crate::{TARGET_PREAMBLE, TARGET_TRAILER, crc16_xmodem};

    #[test]
    fn request_service_reports_the_profile_services() {
        let mut extra = std::vec![2];
        extra.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
        extra.extend_from_slice(&TARGET_SERVICE_READ_WRITE.to_le_bytes());
        let request = target_request(CMD_REQUEST_SERVICE, &target_data(&extra));

        let (tx, len) = request_service_response(&request).expect("request service response");

        assert_eq!(len, TARGET_PREAMBLE + 19 + TARGET_TRAILER);
        assert_eq!(&tx[..TARGET_PREAMBLE], &[0; TARGET_PREAMBLE]);
        assert_eq!(&tx[TARGET_PREAMBLE..TARGET_PREAMBLE + 2], &[0xb2, 0x4d]);
        assert_eq!(tx[TARGET_PREAMBLE + 2], 0x0f);
        assert_eq!(tx[TARGET_PREAMBLE + 3], RES_REQUEST_SERVICE);
        assert_eq!(&tx[TARGET_PREAMBLE + 4..TARGET_PREAMBLE + 12], &TARGET_IDM);
        assert_eq!(tx[TARGET_PREAMBLE + 12], 2);
        assert_eq!(&tx[19..23], &[0x01, 0x00, 0x01, 0x00]);
        assert_eq!(crc16_xmodem(&tx[8..8 + 17]), 0);
        assert_eq!(&tx[len - TARGET_TRAILER..len], &[0; TARGET_TRAILER]);
    }

    #[test]
    fn request_service_marks_unknown_nodes_and_finds_the_system() {
        let mut extra = std::vec![3];
        extra.extend_from_slice(&0x1234u16.to_le_bytes());
        extra.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
        extra.extend_from_slice(&TARGET_NO_KEY_VERSION.to_le_bytes());
        let request = target_request(CMD_REQUEST_SERVICE, &target_data(&extra));

        let (tx, len) = request_service_response(&request).expect("request service response");

        assert_eq!(len, TARGET_PREAMBLE + 21 + TARGET_TRAILER);
        assert_eq!(tx[18], 3);
        assert_eq!(&tx[19..21], &[0xff, 0xff]);
        assert_eq!(&tx[21..23], &[0x01, 0x00]);
        assert_eq!(&tx[23..25], &[0x01, 0x00]);
        assert_eq!(crc16_xmodem(&tx[8..8 + 19]), 0);
    }

    #[test]
    fn request_service_rejects_bad_counts_and_idms() {
        let mut empty = TARGET_IDM.to_vec();
        empty.push(0);
        assert!(request_service_response(&target_request(CMD_REQUEST_SERVICE, &empty)).is_none());

        let mut too_many = TARGET_IDM.to_vec();
        too_many.push(33);
        too_many.extend_from_slice(&[0; 66]);
        assert!(
            request_service_response(&target_request(CMD_REQUEST_SERVICE, &too_many)).is_none()
        );

        let mut foreign = [0u8; 8];
        foreign.copy_from_slice(&TARGET_IDM);
        foreign[0] ^= 0x01;
        let mut data = foreign.to_vec();
        data.push(1);
        data.extend_from_slice(&TARGET_SERVICE_READ_ONLY.to_le_bytes());
        assert!(request_service_response(&target_request(CMD_REQUEST_SERVICE, &data)).is_none());

        let mut truncated = target_request(CMD_REQUEST_SERVICE, &target_data(&[1, 0x0b, 0x00]));
        truncated.pop();
        assert!(request_service_response(&truncated).is_none());
    }
}
