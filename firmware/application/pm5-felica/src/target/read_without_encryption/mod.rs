//! Read Without Encryption command and response (U-MAN 4.4.5).

#[cfg(test)]
use super::profile::{TARGET_BLOCK_SIZE, TARGET_IDM, blocks as target_blocks, idm_matches};
#[cfg(test)]
use crate::command::{CMD_READ_WITHOUT_ENCRYPTION, RES_READ_WITHOUT_ENCRYPTION};
#[cfg(test)]
use crate::frame::{MAX_FRAME, request_payload, target_frame};

/// Status Flag1 for successful completion (U-MAN 4.5.1).
pub const STATUS_FLAG1_OK: u8 = 0x00;
/// Status Flag1 for an error that is not tied to a list element (U-MAN 4.5.1).
pub const STATUS_FLAG1_GENERAL: u8 = 0xff;
/// Status Flag2 for successful completion (U-MAN Table 4-11).
pub const STATUS_FLAG2_OK: u8 = 0x00;
/// Status Flag2 `a1h`: Number of Service or Number of Node is out of range.
pub const STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE: u8 = 0xa1;
/// Status Flag2 `a2h`: Number of Block is out of range.
pub const STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK: u8 = 0xa2;
/// Status Flag2 `a3h`: a Block List Service Code List Order is out of range.
pub const STATUS_FLAG2_ILLEGAL_SERVICE_ORDER: u8 = 0xa3;
/// Status Flag2 `a6h`: a Node in the Service Code List does not exist.
pub const STATUS_FLAG2_ILLEGAL_SERVICE_CODE: u8 = 0xa6;
/// Status Flag2 `a7h`: a Block List Access Mode is not `000b`.
pub const STATUS_FLAG2_ILLEGAL_ACCESS_MODE: u8 = 0xa7;
/// Status Flag2 `a8h`: a Block Number exceeds the Blocks assigned to the
/// Service.
pub const STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER: u8 = 0xa8;

/// Maximum Number of Service in a Read Without Encryption request
/// (U-MAN 4.4.5).
pub const MAX_READ_SERVICES: usize = 16;
/// Maximum Number of Block this target returns in one Read Without
/// Encryption response. Eight 16-byte Blocks keep the whole target frame
/// inside [`MAX_FRAME`](crate::MAX_FRAME).
pub const MAX_READ_BLOCKS: usize = 8;

/// Builds a Read Without Encryption error response.
///
/// Status Flag1 locates the failing Block List or Service Code List element
/// (1-based), or is `ffh` when the error is not tied to a list element.
/// Status Flag2 is the detail from U-MAN Table 4-12.
#[cfg(test)]
fn read_error(status_flag1: u8, status_flag2: u8) -> Option<([u8; MAX_FRAME], usize)> {
    target_frame(
        &TARGET_IDM,
        RES_READ_WITHOUT_ENCRYPTION,
        &[status_flag1, status_flag2],
    )
}

/// Builds the response to a Read Without Encryption command (U-MAN 4.4.5).
///
/// Command packet: code `06h`, IDm (8 bytes), Number of Service (1), Service
/// Code List (2m, little endian), Number of Block (1), Block List (2n to 3n
/// bytes). Response packet: code `07h`, IDm (8), Status Flag1 (1), Status
/// Flag2 (1), and on success Number of Block (1) followed by 16n Block Data
/// bytes.
///
/// A successful response is Status Flag1 `00h`, Status Flag2 `00h`, Number of
/// Block, and the 16-byte Block Data in request order. An unknown service, an
/// unknown block, an out-of-range list order, or a non-zero Access Mode returns
/// the corresponding Status Flag pair from U-MAN 4.5 instead of Block Data.
#[cfg(test)]
pub fn read_without_encryption_response(request: &[u8]) -> Option<([u8; MAX_FRAME], usize)> {
    let payload = request_payload(request, CMD_READ_WITHOUT_ENCRYPTION)?;
    if payload.len() < 11 || !idm_matches(payload) {
        return None;
    }

    let service_count = payload[9] as usize;
    if service_count == 0 || service_count > MAX_READ_SERVICES {
        return read_error(STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_SERVICE);
    }
    let service_end = 10 + 2 * service_count;
    if payload.len() < service_end + 1 {
        return None;
    }

    let mut services = [0u16; MAX_READ_SERVICES];
    for (index, service) in payload[10..service_end]
        .as_chunks::<2>()
        .0
        .iter()
        .enumerate()
    {
        services[index] = u16::from_le_bytes(*service);
    }
    for (index, &service) in services[..service_count].iter().enumerate() {
        if target_blocks(service).is_none() {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_SERVICE_CODE);
        }
    }

    let block_count = payload[service_end] as usize;
    if block_count == 0 || block_count > MAX_READ_BLOCKS {
        return read_error(STATUS_FLAG1_GENERAL, STATUS_FLAG2_ILLEGAL_NUMBER_OF_BLOCK);
    }

    let mut blocks = [(0usize, 0u16); MAX_READ_BLOCKS];
    let mut cursor = service_end + 1;
    for (index, block) in blocks.iter_mut().take(block_count).enumerate() {
        let &d0 = payload.get(cursor)?;
        let access_mode = (d0 >> 4) & 0x07;
        let service_order = (d0 & 0x0f) as usize;
        if access_mode != 0 {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_ACCESS_MODE);
        }
        if service_order >= service_count {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_SERVICE_ORDER);
        }
        let (block_number, element_len) = if d0 & 0x80 != 0 {
            let &d1 = payload.get(cursor + 1)?;
            (u16::from(d1), 2)
        } else {
            let &d1 = payload.get(cursor + 1)?;
            let &d2 = payload.get(cursor + 2)?;
            (u16::from_le_bytes([d1, d2]), 3)
        };
        *block = (service_order, block_number);
        cursor += element_len;
    }
    if cursor != payload.len() {
        return None;
    }

    let mut data = [0u8; 3 + TARGET_BLOCK_SIZE * MAX_READ_BLOCKS];
    data[0] = STATUS_FLAG1_OK;
    data[1] = STATUS_FLAG2_OK;
    data[2] = block_count as u8;
    for (index, &(service_order, block_number)) in blocks[..block_count].iter().enumerate() {
        let Some(service_blocks) = target_blocks(services[service_order]) else {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_SERVICE_CODE);
        };
        let Some(block) = service_blocks.get(block_number as usize) else {
            return read_error((index + 1) as u8, STATUS_FLAG2_ILLEGAL_BLOCK_NUMBER);
        };
        let offset = 3 + TARGET_BLOCK_SIZE * index;
        data[offset..offset + TARGET_BLOCK_SIZE].copy_from_slice(block);
    }

    target_frame(
        &TARGET_IDM,
        RES_READ_WITHOUT_ENCRYPTION,
        &data[..3 + TARGET_BLOCK_SIZE * block_count],
    )
}

#[cfg(test)]
mod tests;
