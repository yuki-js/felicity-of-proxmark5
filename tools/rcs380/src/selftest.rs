//! One-session validation of the PM5 FeliCa target profile.

use std::error::Error;
use std::fmt;

use crate::reader::{TARGET_IDM, open_device, remote_target_212f};

/// Timeout for one selftest exchange. The target answers immediately while
/// `pm5ctl felica-emulate` runs; the timeout bounds the wait when it does not.
const SELFTEST_TIMEOUT_MS: u16 = 1000;

const RESPONSE_REQUEST_SERVICE: u8 = 0x03;
const RESPONSE_REQUEST_RESPONSE: u8 = 0x05;
const RESPONSE_READ_WITHOUT_ENCRYPTION: u8 = 0x07;

const TARGET_NODE_COUNT: u8 = 1;
const TARGET_KEY_VERSION: u16 = 0x0001;
const TARGET_MODE: u8 = 0x00;
const STATUS_FLAG_OK: u8 = 0x00;

/// Deterministic Block 0 of profile service `0x0009`, as the PM5 target
/// returns it.
const TARGET_READ_WRITE_BLOCK0: [u8; 16] = [
    0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xad, 0xae, 0xaf,
];

/// One request in the PM5 FeliCa target profile selftest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SelftestCommand {
    RequestService,
    RequestResponse,
    ReadWithoutEncryption,
}

impl SelftestCommand {
    const ALL: [Self; 3] = [
        Self::RequestService,
        Self::RequestResponse,
        Self::ReadWithoutEncryption,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::RequestService => "Request Service",
            Self::RequestResponse => "Request Response",
            Self::ReadWithoutEncryption => "Read Without Encryption",
        }
    }

    fn request_hex(self) -> &'static str {
        match self {
            Self::RequestService => "0d020123456789abcdef010b00",
            Self::RequestResponse => "0a040123456789abcdef",
            Self::ReadWithoutEncryption => "10060123456789abcdef010900018000",
        }
    }
}

/// Why a response did not match the PM5 FeliCa target profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResponseError {
    Missing,
    Length {
        expected: usize,
        actual: usize,
    },
    LengthByte {
        declared: u8,
        actual: usize,
    },
    ResponseCode {
        expected: u8,
        actual: u8,
    },
    Idm {
        actual: [u8; 8],
    },
    NodeCount {
        expected: u8,
        actual: u8,
    },
    KeyVersion {
        expected: u16,
        actual: u16,
    },
    Mode {
        expected: u8,
        actual: u8,
    },
    StatusFlag1 {
        expected: u8,
        actual: u8,
    },
    StatusFlag2 {
        expected: u8,
        actual: u8,
    },
    BlockCount {
        expected: u8,
        actual: u8,
    },
    BlockData {
        expected: [u8; 16],
        actual: [u8; 16],
    },
}

impl fmt::Display for ResponseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => write!(f, "no response"),
            Self::Length { expected, actual } => {
                write!(f, "wrong length: expected {expected} bytes, got {actual}")
            }
            Self::LengthByte { declared, actual } => write!(
                f,
                "length byte {declared:#04x} does not match {actual} bytes"
            ),
            Self::ResponseCode { expected, actual } => write!(
                f,
                "wrong response code: expected {expected:#04x}, got {actual:#04x}"
            ),
            Self::Idm { actual } => write!(f, "wrong IDm: {}", hex::encode(actual)),
            Self::NodeCount { expected, actual } => {
                write!(f, "wrong node count: expected {expected}, got {actual}")
            }
            Self::KeyVersion { expected, actual } => write!(
                f,
                "wrong key version: expected {expected:#06x}, got {actual:#06x}"
            ),
            Self::Mode { expected, actual } => {
                write!(f, "wrong mode: expected {expected:#04x}, got {actual:#04x}")
            }
            Self::StatusFlag1 { expected, actual } => write!(
                f,
                "wrong Status Flag1: expected {expected:#04x}, got {actual:#04x}"
            ),
            Self::StatusFlag2 { expected, actual } => write!(
                f,
                "wrong Status Flag2: expected {expected:#04x}, got {actual:#04x}"
            ),
            Self::BlockCount { expected, actual } => {
                write!(f, "wrong block count: expected {expected}, got {actual}")
            }
            Self::BlockData { expected, actual } => write!(
                f,
                "wrong block data: expected {}, got {}",
                hex::encode(expected),
                hex::encode(actual)
            ),
        }
    }
}

/// Checks the length byte, response code, and IDm shared by every response,
/// then returns the response data after the IDm.
fn check_header<'a>(
    response: &'a [u8],
    expected_code: u8,
    expected_len: usize,
) -> Result<&'a [u8], ResponseError> {
    debug_assert!(expected_len >= 10, "a response has length, code, and IDm");
    if response.is_empty() {
        return Err(ResponseError::Missing);
    }
    if response.len() != expected_len {
        return Err(ResponseError::Length {
            expected: expected_len,
            actual: response.len(),
        });
    }
    if usize::from(response[0]) != expected_len {
        return Err(ResponseError::LengthByte {
            declared: response[0],
            actual: expected_len,
        });
    }
    if response[1] != expected_code {
        return Err(ResponseError::ResponseCode {
            expected: expected_code,
            actual: response[1],
        });
    }
    let idm: [u8; 8] = response[2..10]
        .try_into()
        .expect("the length check guarantees an IDm");
    if idm != TARGET_IDM {
        return Err(ResponseError::Idm { actual: idm });
    }
    Ok(&response[10..])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RequestServiceFields {
    node_count: u8,
    key_version: u16,
}

fn parse_request_service(response: &[u8]) -> Result<RequestServiceFields, ResponseError> {
    let body = check_header(response, RESPONSE_REQUEST_SERVICE, 13)?;
    let node_count = body[0];
    if node_count != TARGET_NODE_COUNT {
        return Err(ResponseError::NodeCount {
            expected: TARGET_NODE_COUNT,
            actual: node_count,
        });
    }
    let key_version = u16::from_le_bytes([body[1], body[2]]);
    if key_version != TARGET_KEY_VERSION {
        return Err(ResponseError::KeyVersion {
            expected: TARGET_KEY_VERSION,
            actual: key_version,
        });
    }
    Ok(RequestServiceFields {
        node_count,
        key_version,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RequestResponseFields {
    mode: u8,
}

fn parse_request_response(response: &[u8]) -> Result<RequestResponseFields, ResponseError> {
    let body = check_header(response, RESPONSE_REQUEST_RESPONSE, 11)?;
    let mode = body[0];
    if mode != TARGET_MODE {
        return Err(ResponseError::Mode {
            expected: TARGET_MODE,
            actual: mode,
        });
    }
    Ok(RequestResponseFields { mode })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReadWithoutEncryptionFields {
    status_flag1: u8,
    status_flag2: u8,
    block_count: u8,
    block: [u8; 16],
}

fn parse_read_without_encryption(
    response: &[u8],
) -> Result<ReadWithoutEncryptionFields, ResponseError> {
    let body = check_header(response, RESPONSE_READ_WITHOUT_ENCRYPTION, 29)?;
    let status_flag1 = body[0];
    if status_flag1 != STATUS_FLAG_OK {
        return Err(ResponseError::StatusFlag1 {
            expected: STATUS_FLAG_OK,
            actual: status_flag1,
        });
    }
    let status_flag2 = body[1];
    if status_flag2 != STATUS_FLAG_OK {
        return Err(ResponseError::StatusFlag2 {
            expected: STATUS_FLAG_OK,
            actual: status_flag2,
        });
    }
    let block_count = body[2];
    if block_count != 1 {
        return Err(ResponseError::BlockCount {
            expected: 1,
            actual: block_count,
        });
    }
    let block: [u8; 16] = body[3..19]
        .try_into()
        .expect("the length check guarantees one block");
    if block != TARGET_READ_WRITE_BLOCK0 {
        return Err(ResponseError::BlockData {
            expected: TARGET_READ_WRITE_BLOCK0,
            actual: block,
        });
    }
    Ok(ReadWithoutEncryptionFields {
        status_flag1,
        status_flag2,
        block_count,
        block,
    })
}

/// Validates one response and formats its decoded fields for the selftest line.
fn decode_selftest_response(
    command: SelftestCommand,
    response: &[u8],
) -> Result<String, ResponseError> {
    match command {
        SelftestCommand::RequestService => {
            let fields = parse_request_service(response)?;
            Ok(format!(
                "code=0x03 idm={} nodes={} key_version=0x{:04x}",
                hex::encode(TARGET_IDM),
                fields.node_count,
                fields.key_version
            ))
        }
        SelftestCommand::RequestResponse => {
            let fields = parse_request_response(response)?;
            Ok(format!(
                "code=0x05 idm={} mode=0x{:02x}",
                hex::encode(TARGET_IDM),
                fields.mode
            ))
        }
        SelftestCommand::ReadWithoutEncryption => {
            let fields = parse_read_without_encryption(response)?;
            Ok(format!(
                "code=0x07 idm={} status={:02x}/{:02x} blocks={} data={}",
                hex::encode(TARGET_IDM),
                fields.status_flag1,
                fields.status_flag2,
                fields.block_count,
                hex::encode(fields.block)
            ))
        }
    }
}

/// Opens the Port-100 once and checks the three PM5 FeliCa target commands in
/// order. The caller must also run `pm5ctl felica-emulate` on the PM5; this
/// command only sends initiator packets and validates the responses.
pub(crate) fn selftest() -> Result<(), Box<dyn Error>> {
    let mut device = open_device()?;
    let target = remote_target_212f()?;
    let commands = SelftestCommand::ALL;

    println!(
        "selftest: PM5 FeliCa target profile over Port-100 at 212F; run `pm5ctl felica-emulate` on the PM5 at the same time"
    );

    let mut failures = 0usize;
    for (index, &command) in commands.iter().enumerate() {
        let request = hex::decode(command.request_hex())?;
        let prefix = format!(
            "[{}/{}] {} tx={}",
            index + 1,
            commands.len(),
            command.name(),
            hex::encode(&request)
        );

        match device.transceive(&target, &request, Some(SELFTEST_TIMEOUT_MS)) {
            Ok(response) => match decode_selftest_response(command, &response) {
                Ok(fields) => {
                    println!("{prefix} rx={} | OK {fields}", hex::encode(&response));
                }
                Err(error) => {
                    failures += 1;
                    println!("{prefix} rx={} | FAIL {error}", hex::encode(&response));
                }
            },
            Err(error) => {
                failures += 1;
                println!("{prefix} rx=- | FAIL no response: {error}");
            }
        }
    }

    // Release the USB handle before a failing exit.
    drop(device);

    let total = commands.len();
    if failures == 0 {
        println!("PASS: {total}/{total} packets matched the PM5 FeliCa target profile");
        Ok(())
    } else {
        println!("FAIL: {failures}/{total} packets mismatched");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUEST_SERVICE_OK: [u8; 13] = [
        0x0d, 0x03, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x01, 0x00,
    ];
    const REQUEST_RESPONSE_OK: [u8; 11] = [
        0x0b, 0x05, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x00,
    ];
    const READ_OK: [u8; 29] = [
        0x1d, 0x07, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x00, 0x00, 0x01, 0xa0, 0xa1,
        0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xad, 0xae, 0xaf,
    ];

    #[test]
    fn request_service_accepts_the_target_profile_response() {
        assert_eq!(
            parse_request_service(&REQUEST_SERVICE_OK),
            Ok(RequestServiceFields {
                node_count: 1,
                key_version: 0x0001,
            })
        );
    }

    #[test]
    fn request_service_rejects_a_wrong_response_code() {
        let mut response = REQUEST_SERVICE_OK;
        response[1] = 0x04;
        assert_eq!(
            parse_request_service(&response),
            Err(ResponseError::ResponseCode {
                expected: 0x03,
                actual: 0x04,
            })
        );
    }

    #[test]
    fn request_service_rejects_a_foreign_idm() {
        let mut response = REQUEST_SERVICE_OK;
        response[2] = 0x00;
        assert_eq!(
            parse_request_service(&response),
            Err(ResponseError::Idm {
                actual: [0x00, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
            })
        );
    }

    #[test]
    fn request_service_rejects_a_wrong_node_count() {
        let mut response = REQUEST_SERVICE_OK;
        response[10] = 0x02;
        assert_eq!(
            parse_request_service(&response),
            Err(ResponseError::NodeCount {
                expected: 1,
                actual: 2,
            })
        );
    }

    #[test]
    fn request_service_rejects_a_wrong_key_version() {
        let mut response = REQUEST_SERVICE_OK;
        response[11] = 0x02;
        assert_eq!(
            parse_request_service(&response),
            Err(ResponseError::KeyVersion {
                expected: 0x0001,
                actual: 0x0002,
            })
        );
    }

    #[test]
    fn request_response_accepts_the_target_profile_response() {
        assert_eq!(
            parse_request_response(&REQUEST_RESPONSE_OK),
            Ok(RequestResponseFields { mode: 0x00 })
        );
    }

    #[test]
    fn request_response_rejects_a_wrong_mode() {
        let mut response = REQUEST_RESPONSE_OK;
        response[10] = 0x01;
        assert_eq!(
            parse_request_response(&response),
            Err(ResponseError::Mode {
                expected: 0x00,
                actual: 0x01,
            })
        );
    }

    #[test]
    fn read_without_encryption_accepts_the_target_profile_response() {
        assert_eq!(
            parse_read_without_encryption(&READ_OK),
            Ok(ReadWithoutEncryptionFields {
                status_flag1: 0x00,
                status_flag2: 0x00,
                block_count: 1,
                block: TARGET_READ_WRITE_BLOCK0,
            })
        );
    }

    #[test]
    fn read_without_encryption_rejects_status_flags() {
        let mut response = READ_OK;
        response[10] = 0x01;
        assert_eq!(
            parse_read_without_encryption(&response),
            Err(ResponseError::StatusFlag1 {
                expected: 0x00,
                actual: 0x01,
            })
        );

        let mut response = READ_OK;
        response[11] = 0xa8;
        assert_eq!(
            parse_read_without_encryption(&response),
            Err(ResponseError::StatusFlag2 {
                expected: 0x00,
                actual: 0xa8,
            })
        );
    }

    #[test]
    fn read_without_encryption_rejects_a_wrong_block_count() {
        let mut response = READ_OK;
        response[12] = 0x02;
        assert_eq!(
            parse_read_without_encryption(&response),
            Err(ResponseError::BlockCount {
                expected: 1,
                actual: 2,
            })
        );
    }

    #[test]
    fn read_without_encryption_rejects_wrong_block_data() {
        let mut response = READ_OK;
        response[13] = 0x00;
        let mut actual = TARGET_READ_WRITE_BLOCK0;
        actual[0] = 0x00;
        assert_eq!(
            parse_read_without_encryption(&response),
            Err(ResponseError::BlockData {
                expected: TARGET_READ_WRITE_BLOCK0,
                actual,
            })
        );
    }

    #[test]
    fn response_checks_reject_a_truncated_packet() {
        assert_eq!(
            parse_request_service(&REQUEST_SERVICE_OK[..12]),
            Err(ResponseError::Length {
                expected: 13,
                actual: 12,
            })
        );
    }

    #[test]
    fn response_checks_reject_a_length_byte_that_does_not_match() {
        let mut response = REQUEST_SERVICE_OK;
        response[0] = 0x0c;
        assert_eq!(
            parse_request_service(&response),
            Err(ResponseError::LengthByte {
                declared: 0x0c,
                actual: 13,
            })
        );
    }

    #[test]
    fn response_checks_reject_an_empty_packet() {
        assert_eq!(parse_request_service(&[]), Err(ResponseError::Missing));
    }

    #[test]
    fn selftest_decode_reports_the_expected_fields() {
        assert_eq!(
            decode_selftest_response(SelftestCommand::RequestService, &REQUEST_SERVICE_OK),
            Ok("code=0x03 idm=0123456789abcdef nodes=1 key_version=0x0001".to_string())
        );
        assert_eq!(
            decode_selftest_response(SelftestCommand::RequestResponse, &REQUEST_RESPONSE_OK),
            Ok("code=0x05 idm=0123456789abcdef mode=0x00".to_string())
        );
        assert_eq!(
            decode_selftest_response(SelftestCommand::ReadWithoutEncryption, &READ_OK),
            Ok(
                "code=0x07 idm=0123456789abcdef status=00/00 blocks=1 data=a0a1a2a3a4a5a6a7a8a9aaabacadaeaf"
                    .to_string()
            )
        );
    }

    #[test]
    fn selftest_requests_have_matching_length_bytes() {
        for command in SelftestCommand::ALL {
            let bytes = hex::decode(command.request_hex()).expect("selftest request is hex");
            assert!(!bytes.is_empty(), "{}", command.name());
            assert_eq!(
                usize::from(bytes[0]),
                bytes.len(),
                "{} length byte",
                command.name()
            );
        }
    }
}
