//! Flash controller helpers from `at32f435_437_flash.h`.

/// Flash operation is busy.
pub const FLASH_OPERATE_BUSY: u32 = 0;
/// Flash program error.
pub const FLASH_PROGRAM_ERROR: u32 = 1;
/// Flash erase/program protection error.
pub const FLASH_EPP_ERROR: u32 = 2;
/// Flash operation completed.
pub const FLASH_OPERATE_DONE: u32 = 3;
/// Flash operation timed out.
pub const FLASH_OPERATE_TIMEOUT: u32 = 4;

unsafe extern "C" {
    /// Unlocks flash for erase/program operations.
    pub fn flash_unlock();
    /// Locks flash.
    pub fn flash_lock();
    /// Erases one 4 KB sector containing `sector_address`.
    pub fn flash_sector_erase(sector_address: u32) -> u32;
    /// Erases one 128 KB block containing `block_address`.
    pub fn flash_block_erase(block_address: u32) -> u32;
    /// Programs one word at `address`.
    pub fn flash_word_program(address: u32, data: u32) -> u32;
    /// Programs one halfword at `address`.
    pub fn flash_halfword_program(address: u32, data: u16) -> u32;
    /// Programs one byte at `address`.
    pub fn flash_byte_program(address: u32, data: u8) -> u32;
}
