//! Profile storage in the last 128 KB flash block.
//!
//! The PM5 image starts at 0x08004000 and may occupy up to 880 KB. The last
//! 128 KB block (0x080E0000..0x08100000) is reserved for one profile slot.
//! Writing erases the whole block and programs words; a power loss during a
//! write leaves a bad CRC and boot falls back to the default profile.

use at32_spl_sys::{
    FLASH_OPERATE_DONE, flash_block_erase, flash_lock, flash_unlock, flash_word_program,
};

/// Start address of the profile storage block.
pub const PROFILE_FLASH_BASE: u32 = 0x080E_0000;
/// Size of the profile storage block in bytes.
pub const PROFILE_FLASH_SIZE: usize = 0x2_0000;

fn in_region(offset: usize, len: usize) -> bool {
    offset
        .checked_add(len)
        .is_some_and(|end| end <= PROFILE_FLASH_SIZE)
}

/// Reads bytes from the profile storage region.
pub fn read(offset: usize, buf: &mut [u8]) -> bool {
    if !in_region(offset, buf.len()) {
        return false;
    }
    let src = (PROFILE_FLASH_BASE as usize + offset) as *const u8;
    for (i, byte) in buf.iter_mut().enumerate() {
        // SAFETY: the range is bounds-checked against the reserved flash region.
        *byte = unsafe { core::ptr::read_volatile(src.add(i)) };
    }
    true
}

/// Erases the profile storage block.
pub fn erase() -> bool {
    // SAFETY: flash operations are performed on the reserved profile block.
    unsafe {
        flash_unlock();
        let status = flash_block_erase(PROFILE_FLASH_BASE);
        flash_lock();
        status == FLASH_OPERATE_DONE
    }
}

/// Programs data into an already-erased profile storage block.
pub fn write(offset: usize, data: &[u8]) -> bool {
    if !in_region(offset, data.len()) {
        return false;
    }
    if !offset.is_multiple_of(4) {
        return false;
    }
    if data.is_empty() {
        return true;
    }

    // SAFETY: flash operations are performed on the reserved profile block.
    unsafe {
        flash_unlock();
        let mut ok = true;
        let mut i = 0usize;
        while i < data.len() {
            let mut bytes = [0xFFu8; 4];
            let chunk = (data.len() - i).min(4);
            bytes[..chunk].copy_from_slice(&data[i..i + chunk]);
            let word = u32::from_le_bytes(bytes);
            let addr = PROFILE_FLASH_BASE + (offset + i) as u32;
            let status = flash_word_program(addr, word);
            if status != FLASH_OPERATE_DONE {
                ok = false;
                break;
            }
            i += 4;
        }
        flash_lock();
        ok
    }
}
