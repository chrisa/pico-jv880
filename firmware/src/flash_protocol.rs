//! Shared, lockstep SRAM mailbox layout. All fields are little-endian u32s.
//!
//! Host owns FREE slots, writes data and descriptors, flushes debug writes,
//! then publishes READY last. H8 acquires READY, owns BUSY, and publishes DONE
//! only after PCM has verified flash. Host collects results before freeing the
//! slot. Neither side touches a slot's data while the other side owns it.
//! PCM uses the same publication rule: H8 fills its buffer/command, drains SWD
//! writes, then sets PCM_BUSY; the worker publishes PCM_READY after readback.
#![allow(dead_code)]

pub const BLOCK_BYTES: usize = 65536;
pub const FLASH_BYTES: usize = 4 * 1024 * 1024;
pub const BLOCKS: usize = FLASH_BYTES / BLOCK_BYTES;
pub const MAGIC_VALUE: u32 = 0x5043_4d46;
pub const SLOTS: usize = 2;

pub const MAGIC: usize = 0;
pub const STATUS: usize = 1;
pub const ERROR: usize = 2;
pub const STAGE: usize = 3;
pub const OFFSET: usize = 4;
pub const DETAIL: usize = 5;
pub const COMPLETED: usize = 6;
pub const HEADER_WORDS: usize = 8;
pub const SLOT_WORDS: usize = 12;
pub const CONTROL_WORDS: usize = HEADER_WORDS + SLOTS * SLOT_WORDS;
pub const MAILBOX_WORDS: usize = CONTROL_WORDS + SLOTS * BLOCK_BYTES / 4;

pub const STARTING: u32 = 0;
pub const RUNNING: u32 = 1;
pub const FINISHED: u32 = 2;
pub const FAILED: u32 = 3;
pub const FREE: u32 = 0;
pub const READY: u32 = 1;
pub const BUSY: u32 = 2;
pub const DONE: u32 = 3;

pub const SLOT_STATE: usize = 0;
pub const SLOT_SEQUENCE: usize = 1;
pub const SLOT_OFFSET: usize = 2;
pub const SLOT_LENGTH: usize = 3;
pub const SLOT_CRC: usize = 4;
pub const SLOT_ERROR: usize = 5;
pub const SLOT_UPLOAD_US: usize = 6;
pub const SLOT_FLASH_US: usize = 7;
pub const SLOT_ERASE_US: usize = 8;
pub const SLOT_PROGRAM_US: usize = 9;
pub const SLOT_VERIFY_US: usize = 10;

pub const STAGE_INIT: u32 = 1;
pub const STAGE_CONNECT: u32 = 2;
pub const STAGE_WORKER: u32 = 3;
pub const STAGE_HOST: u32 = 4;
pub const STAGE_UPLOAD: u32 = 5;
pub const STAGE_FLASH: u32 = 6;
pub const ERR_PANIC: u32 = 1;
pub const ERR_TIMEOUT: u32 = 2;
pub const ERR_COMMAND: u32 = 3;
pub const ERR_CRC: u32 = 4;
pub const ERR_VERIFY: u32 = 5;
pub const ERR_WORKER: u32 = 6;

pub const PCM_BUFFER: u32 = 0x2005_0000;
pub const PCM_CONTROL: u32 = 0x2006_0000;
pub const PCM_STATE: usize = 0;
pub const PCM_OFFSET: usize = 1;
pub const PCM_LENGTH: usize = 2;
pub const PCM_CRC: usize = 3;
pub const PCM_ERROR: usize = 4;
pub const PCM_DETAIL: usize = 5;
pub const PCM_ERASE_US: usize = 6;
pub const PCM_PROGRAM_US: usize = 7;
pub const PCM_VERIFY_US: usize = 8;
pub const PCM_WORDS: usize = 9;
pub const PCM_STARTING: u32 = 0;
pub const PCM_READY: u32 = 1;
pub const PCM_BUSY: u32 = 2;
pub const PCM_FAILED: u32 = 3;

pub const fn slot(index: usize) -> usize {
    HEADER_WORDS + index * SLOT_WORDS
}
pub const fn buffer(index: usize) -> usize {
    CONTROL_WORDS + index * BLOCK_BYTES / 4
}
pub fn valid_block(offset: u32, length: u32) -> bool {
    length == BLOCK_BYTES as u32
        && offset % BLOCK_BYTES as u32 == 0
        && offset <= (FLASH_BYTES - BLOCK_BYTES) as u32
}

/// CRC-32/ISO-HDLC, reflected polynomial, initial/final XOR of all ones.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc_reference() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
    }
    #[test]
    fn flash_bounds() {
        assert!(valid_block(0, BLOCK_BYTES as u32));
        assert!(valid_block(
            (FLASH_BYTES - BLOCK_BYTES) as u32,
            BLOCK_BYTES as u32
        ));
        assert!(!valid_block(FLASH_BYTES as u32, BLOCK_BYTES as u32));
        assert!(!valid_block(u32::MAX, BLOCK_BYTES as u32));
        assert!(!valid_block(1, BLOCK_BYTES as u32));
        assert!(!valid_block(0, 256));
    }
}
