#![no_std]
#![forbid(unsafe_code)]
//! FeliCa polling frame parser, target responses, and diagnostics.
//!
//! The FPGA SSC delivers demodulated bytes with the bit order reversed. The
//! sync (`0xB24D`), the length byte, and the CRC are found at a bit offset
//! inside that stream, in either polarity. This parser follows the state
//! machine from the C reference and keeps the same diagnostics.
//!
//! The target side builds answers for Polling, Request Service, Request
//! Response, and Read Without Encryption from a fixed card profile.
//!
//! The crate root is a re-export surface. The implementation lives in:
//! `command`/`crc`/`frame`/`parser` for the wire layer, `poll` for the reader
//! side, and `target` for the fixed target profile and its responses.

mod command;
mod crc;
mod frame;
mod parser;
mod poll;
mod profile;
mod read_without_encryption;
pub mod secure;
mod target;

#[cfg(test)]
mod test_support;

#[cfg(test)]
extern crate std;

pub use command::{
    CMD_AUTHENTICATION1, CMD_AUTHENTICATION2, CMD_GET_SYSTEM_STATUS, CMD_POLLING, CMD_READ,
    CMD_READ_WITHOUT_ENCRYPTION, CMD_REQUEST_RESPONSE, CMD_REQUEST_SERVICE, CMD_REQUEST_SERVICE_V2,
    CMD_REQUEST_SPECIFICATION_VERSION, CMD_REQUEST_SYSTEM_CODE, CMD_RESET_MODE,
    CMD_SEARCH_SERVICE_CODE, CMD_WRITE, CMD_WRITE_WITHOUT_ENCRYPTION, RES_AUTHENTICATION1,
    RES_AUTHENTICATION2, RES_GET_SYSTEM_STATUS, RES_POLLING, RES_READ, RES_READ_WITHOUT_ENCRYPTION,
    RES_REQUEST_RESPONSE, RES_REQUEST_SERVICE, RES_REQUEST_SERVICE_V2,
    RES_REQUEST_SPECIFICATION_VERSION, RES_REQUEST_SYSTEM_CODE, RES_RESET_MODE,
    RES_SEARCH_SERVICE_CODE, RES_WRITE, RES_WRITE_WITHOUT_ENCRYPTION,
};
pub use crc::crc16_xmodem;
pub use frame::{
    MAX_FRAME, SYNC, TARGET_FRAME_OVERHEAD, TARGET_MAX_DATA, TARGET_PREAMBLE, TARGET_TRAILER,
    response_frame, target_frame, target_response_frame,
};
pub use parser::{FelicaParser, State};
pub use poll::{
    POLL_FRAME_LEN, POLL_REQUEST_LEN, POLL_RESPONSE_LEN, POLL_RESPONSE_MAX,
    POLL_RESPONSE_MAX_FRAME, POLL_RESPONSE_PREAMBLE, POLL_RESPONSE_TRAILER, PollRequest,
    PollResult, RAW_DIAG_LEN, parse_poll, parse_poll_request, poll_frame, poll_request,
    poll_response, polling_system_matches, target_response,
};
pub use read_without_encryption::{
    ReadWithoutEncryptionResponse, parse_read_without_encryption_response,
    read_without_encryption_request,
};
pub use profile::{
    AreaProfile, BLOCK_SIZE, CardProfile, MAX_AREAS, MAX_BLOCKS, MAX_SERVICES, MAX_SYSTEMS,
    PROFILE_MAGIC, PROFILE_VERSION, ServiceProfile, StoreError, SystemProfile, decode_stored,
    encode_stored,
};
pub use target::{
    MAX_READ_BLOCKS, MAX_READ_SERVICES, STATUS_FLAG1_GENERAL, STATUS_FLAG1_OK,
    STATUS_FLAG2_ILLEGAL_ACCESS_MODE, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER,
    STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK, STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE,
    STATUS_FLAG2_ILLEGAL_SERVICE_CODE, STATUS_FLAG2_ILLEGAL_SERVICE_ORDER, STATUS_FLAG2_OK,
    TargetReply, TargetSession, get_system_status_response_for, read_without_encryption_response_for,
    request_response_response_for, request_service_response_for, request_service_v2_response_for,
    request_specification_version_response_for, request_system_code_response_for,
    reset_mode_response_for, search_service_code_response_for, write_without_encryption_response_for,
};
#[cfg(test)]
pub use target::{
    TARGET_BLOCK_SIZE, TARGET_IDM, TARGET_MODE, TARGET_NO_KEY_VERSION, TARGET_NODE_KEY_VERSION,
    TARGET_PMM, TARGET_READ_ONLY_BLOCK_COUNT, TARGET_READ_ONLY_BLOCKS,
    TARGET_READ_WRITE_BLOCK_COUNT, TARGET_READ_WRITE_BLOCKS, TARGET_SERVICE_READ_ONLY,
    TARGET_SERVICE_READ_WRITE, TARGET_SYSTEM_CODE, read_without_encryption_response,
    request_response_response, request_service_response,
};
