//! Read Without Encryption command and response (U-MAN 4.4.5).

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
/// Status Flag2 `a5h`: the Service attribute does not permit this access
/// (authentication required, or read-only for a write).
pub const STATUS_FLAG2_ILLEGAL_SERVICE_ATTRIBUTE: u8 = 0xa5;
/// Status Flag2 `a6h`: a Node in the Service Code List does not exist.
pub const STATUS_FLAG2_ILLEGAL_SERVICE_CODE: u8 = 0xa6;
/// Status Flag2 `a4h`: the Service Code List contains the System node or a
/// Service Attribute that Table 3-2 does not define.
pub const STATUS_FLAG2_ILLEGAL_SERVICE_TYPE: u8 = 0xa4;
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

#[cfg(test)]
mod tests;
