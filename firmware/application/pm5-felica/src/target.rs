//! Fixed FeliCa target profile and non-Polling command responses.

mod authentication;
mod card;
#[cfg(test)]
mod profile;
mod read;
mod read_without_encryption;
#[cfg(test)]
mod request_response;
#[cfg(test)]
mod request_service;
mod session;
mod write;

pub use card::{
    get_system_status_response_for, read_without_encryption_response_for,
    request_response_response_for, request_service_response_for, request_service_v2_response_for,
    request_specification_version_response_for, request_system_code_response_for,
    reset_mode_response_for, search_service_code_response_for, write_without_encryption_response_for,
};
#[cfg(test)]
pub use profile::{
    TARGET_BLOCK_SIZE, TARGET_IDM, TARGET_MODE, TARGET_NO_KEY_VERSION, TARGET_NODE_KEY_VERSION,
    TARGET_PMM, TARGET_READ_ONLY_BLOCK_COUNT, TARGET_READ_ONLY_BLOCKS,
    TARGET_READ_WRITE_BLOCK_COUNT, TARGET_READ_WRITE_BLOCKS, TARGET_SERVICE_READ_ONLY,
    TARGET_SERVICE_READ_WRITE, TARGET_SYSTEM_CODE,
};
#[cfg(test)]
pub use read_without_encryption::read_without_encryption_response;
pub use read_without_encryption::{
    MAX_READ_BLOCKS, MAX_READ_SERVICES, STATUS_FLAG1_GENERAL, STATUS_FLAG1_OK,
    STATUS_FLAG2_ILLEGAL_ACCESS_MODE, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER,
    STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK, STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE,
    STATUS_FLAG2_ILLEGAL_SERVICE_CODE, STATUS_FLAG2_ILLEGAL_SERVICE_ORDER, STATUS_FLAG2_OK,
};
#[cfg(test)]
pub use request_response::request_response_response;
#[cfg(test)]
pub use request_service::request_service_response;
pub use session::{TargetReply, TargetSession};
