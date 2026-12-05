//! Registers of the Digital Motion Processor (DMP).
//!
//! The register map (revision 4.0) does not list these registers; it marks `USER_CTRL` bits 7
//! and 3 and `INT_ENABLE` / `INT_STATUS` bit 1 as reserved. The InvenSense Motion Driver
//! (`inv_mpu.c`) and i2cdevlib use them identically. `docs/research/dmp.md` in the repository
//! has the sources.
//!
//! The DMP memory is 256-byte banks. To access it, write the bank to [`BankSel`] and the byte
//! address in the bank to [`MemStartAddr`], then read or write [`MemRW`]: each byte moves the
//! address on. The memory is volatile, and accessible only while the device is awake.

use bitfield_struct::bitfield;

/// Size of one DMP memory bank, in bytes.
pub const DMP_BANK_SIZE: u16 = 256;

/// `BANK_SEL` (0x6D): the DMP memory bank that [`MemRW`] accesses.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct BankSel {
    /// `MEM_SEL`: the memory bank, 0 to 31.
    #[bits(5)]
    pub mem_sel: u8,
    /// `CFG_USER_BANK`: selects the user bank. The Motion Driver leaves it clear.
    pub cfg_user_bank: bool,
    /// `PRFTCH_EN`: prefetch. The Motion Driver leaves it clear.
    pub prftch_en: bool,
    #[bits(1)]
    __: u8,
}

writable_register!(BankSel, 0x6D);

byte_register!(
    /// `MEM_START_ADDR` (0x6E): the byte address in the bank of [`BankSel`]. Each byte through
    /// [`MemRW`] moves it on.
    MemStartAddr,
    0x6E,
    writable_register
);

byte_register!(
    /// `MEM_R_W` (0x6F): the data port of the DMP memory. A burst stays on this register and
    /// moves through the memory.
    MemRW,
    0x6F,
    writable_register
);

byte_register!(
    /// `PRGM_START_H` (0x70, `DMP_CFG_1`): the DMP program start address, bits 15 to 8.
    /// Write it together with [`PrgmStartL`] in one burst.
    PrgmStartH,
    0x70,
    writable_register
);

byte_register!(
    /// `PRGM_START_L` (0x71, `DMP_CFG_2`): the DMP program start address, bits 7 to 0.
    PrgmStartL,
    0x71,
    writable_register
);
