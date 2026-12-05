//! Access to the memory of the Digital Motion Processor (DMP).
//!
//! The driver reads and writes the DMP memory and sets the program start address, so a crate
//! on top can load and run a DMP program. It ships no program: the InvenSense images are
//! proprietary (see `docs/research/dmp.md` in the repository).
//!
//! The memory is 256-byte banks, addressed here as one 16-bit address: the bank in bits 12
//! to 8, the byte in bits 7 to 0. Transfers go in chunks of at most [`DMP_CHUNK_LEN`] bytes
//! that never cross a bank, as the InvenSense Motion Driver does.

use mpu6050_registers::{BankSel, DMP_BANK_SIZE};

/// Longest transfer to or from the DMP memory, in bytes: `LOAD_CHUNK` of the Motion Driver.
pub const DMP_CHUNK_LEN: usize = 16;

/// The highest DMP memory address that `BANK_SEL` reaches: bank 31, byte 255.
pub const DMP_MAX_ADDRESS: u16 = 0x1FFF;

/// One transfer to or from the DMP memory.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) struct Chunk {
    /// The `BANK_SEL` and `MEM_START_ADDR` bytes, to write in one burst from `BANK_SEL`.
    pub(crate) select: [u8; 2],
    /// The number of bytes: 1 to [`DMP_CHUNK_LEN`].
    pub(crate) len: usize,
}

/// Returns the next transfer of `remaining` bytes from `address` on: as long as possible, at
/// most [`DMP_CHUNK_LEN`] bytes, and within one bank.
///
/// Returns `None` for `remaining == 0`, or if `address` is beyond [`DMP_MAX_ADDRESS`].
pub(crate) fn next_chunk(address: u16, remaining: usize) -> Option<Chunk> {
    if remaining == 0 || address > DMP_MAX_ADDRESS {
        return None;
    }

    let [bank, offset] = address.to_be_bytes();
    let bank_left = usize::from(DMP_BANK_SIZE).saturating_sub(usize::from(offset));
    let len = remaining.min(DMP_CHUNK_LEN).min(bank_left);
    let bank = BankSel::new().with_mem_sel(bank);

    Some(Chunk {
        select: [bank.into(), offset],
        len,
    })
}

/// Returns `true` if `len` bytes from `address` on fit below [`DMP_MAX_ADDRESS`].
pub(crate) fn fits(address: u16, len: usize) -> bool {
    let end = usize::from(address).saturating_add(len);

    end <= usize::from(DMP_MAX_ADDRESS).saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks a split at the chunk length and at the bank end.
    #[test]
    fn chunks_stop_at_the_bank_end() {
        assert_eq!(
            next_chunk(0x0100, 40),
            Some(Chunk {
                select: [1, 0],
                len: 16
            })
        );
        assert_eq!(
            next_chunk(0x02FA, 40),
            Some(Chunk {
                select: [2, 0xFA],
                len: 6
            })
        );
        assert_eq!(next_chunk(0x2000, 1), None);
        assert_eq!(next_chunk(0, 0), None);
    }

    /// Checks the range limit.
    #[test]
    fn range_ends_at_bank_31() {
        assert!(fits(0x1FF0, 16));
        assert!(!fits(0x1FF0, 17));
        assert!(fits(0, 0x2000));
    }
}
