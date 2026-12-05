//! Registers of the auxiliary I²C master, which reads external sensors on `AUX_DA` and `AUX_CL`.

use crate::types::I2cMasterClock;
use bitfield_struct::bitfield;

/// `I2C_MST_CTRL` (0x24): auxiliary I²C master setup.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cMstCtrl {
    /// `I2C_MST_CLK`: bus clock.
    #[bits(4)]
    pub i2c_mst_clk: I2cMasterClock,
    /// `I2C_MST_P_NSR`: stop instead of restart between two slave reads.
    pub i2c_mst_p_nsr: bool,
    /// `SLV_3_FIFO_EN`: writes the external sensor data of slave 3 into the FIFO.
    pub slv_3_fifo_en: bool,
    /// `WAIT_FOR_ES`: delays the data-ready interrupt until the external sensor data is loaded.
    pub wait_for_es: bool,
    /// `MULT_MST_EN`: multi-master capability.
    pub mult_mst_en: bool,
}

writable_register!(I2cMstCtrl, 0x24);

/// `I2C_SLV0_ADDR` (0x25): bus address of slave 0.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv0Addr {
    /// 7-bit bus address of the slave.
    #[bits(7)]
    pub address: u8,
    /// Direction: `true` reads from the slave, `false` writes to it.
    pub read: bool,
}

writable_register!(I2cSlv0Addr, 0x25);

byte_register!(
    /// `I2C_SLV0_REG` (0x26): first register of slave 0 to read or write.
    I2cSlv0Reg,
    0x26,
    writable_register
);

/// `I2C_SLV0_CTRL` (0x27): transfer setup of slave 0.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv0Ctrl {
    /// `I2C_SLV0_LEN`: number of bytes to read (0 to 15). 0 turns the transfer off.
    #[bits(4)]
    pub length: u8,
    /// `I2C_SLV0_GRP`: word pairs end at odd register addresses (`true`) or even ones (`false`).
    pub grp: bool,
    /// `I2C_SLV0_REG_DIS`: transfers data only, without the register address.
    pub reg_dis: bool,
    /// `I2C_SLV0_BYTE_SW`: swaps the bytes of each word pair.
    pub byte_sw: bool,
    /// `I2C_SLV0_EN`: enables the transfer at the sample rate.
    pub en: bool,
}

writable_register!(I2cSlv0Ctrl, 0x27);

/// `I2C_SLV1_ADDR` (0x28): bus address of slave 1.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv1Addr {
    /// 7-bit bus address of the slave.
    #[bits(7)]
    pub address: u8,
    /// Direction: `true` reads from the slave, `false` writes to it.
    pub read: bool,
}

writable_register!(I2cSlv1Addr, 0x28);

byte_register!(
    /// `I2C_SLV1_REG` (0x29): first register of slave 1 to read or write.
    I2cSlv1Reg,
    0x29,
    writable_register
);

/// `I2C_SLV1_CTRL` (0x2A): transfer setup of slave 1.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv1Ctrl {
    /// `I2C_SLV1_LEN`: number of bytes to read (0 to 15). 0 turns the transfer off.
    #[bits(4)]
    pub length: u8,
    /// `I2C_SLV1_GRP`: word pairs end at odd register addresses (`true`) or even ones (`false`).
    pub grp: bool,
    /// `I2C_SLV1_REG_DIS`: transfers data only, without the register address.
    pub reg_dis: bool,
    /// `I2C_SLV1_BYTE_SW`: swaps the bytes of each word pair.
    pub byte_sw: bool,
    /// `I2C_SLV1_EN`: enables the transfer at the sample rate.
    pub en: bool,
}

writable_register!(I2cSlv1Ctrl, 0x2A);

/// `I2C_SLV2_ADDR` (0x2B): bus address of slave 2.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv2Addr {
    /// 7-bit bus address of the slave.
    #[bits(7)]
    pub address: u8,
    /// Direction: `true` reads from the slave, `false` writes to it.
    pub read: bool,
}

writable_register!(I2cSlv2Addr, 0x2B);

byte_register!(
    /// `I2C_SLV2_REG` (0x2C): first register of slave 2 to read or write.
    I2cSlv2Reg,
    0x2C,
    writable_register
);

/// `I2C_SLV2_CTRL` (0x2D): transfer setup of slave 2.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv2Ctrl {
    /// `I2C_SLV2_LEN`: number of bytes to read (0 to 15). 0 turns the transfer off.
    #[bits(4)]
    pub length: u8,
    /// `I2C_SLV2_GRP`: word pairs end at odd register addresses (`true`) or even ones (`false`).
    pub grp: bool,
    /// `I2C_SLV2_REG_DIS`: transfers data only, without the register address.
    pub reg_dis: bool,
    /// `I2C_SLV2_BYTE_SW`: swaps the bytes of each word pair.
    pub byte_sw: bool,
    /// `I2C_SLV2_EN`: enables the transfer at the sample rate.
    pub en: bool,
}

writable_register!(I2cSlv2Ctrl, 0x2D);

/// `I2C_SLV3_ADDR` (0x2E): bus address of slave 3.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv3Addr {
    /// 7-bit bus address of the slave.
    #[bits(7)]
    pub address: u8,
    /// Direction: `true` reads from the slave, `false` writes to it.
    pub read: bool,
}

writable_register!(I2cSlv3Addr, 0x2E);

byte_register!(
    /// `I2C_SLV3_REG` (0x2F): first register of slave 3 to read or write.
    I2cSlv3Reg,
    0x2F,
    writable_register
);

/// `I2C_SLV3_CTRL` (0x30): transfer setup of slave 3.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv3Ctrl {
    /// `I2C_SLV3_LEN`: number of bytes to read (0 to 15). 0 turns the transfer off.
    #[bits(4)]
    pub length: u8,
    /// `I2C_SLV3_GRP`: word pairs end at odd register addresses (`true`) or even ones (`false`).
    pub grp: bool,
    /// `I2C_SLV3_REG_DIS`: transfers data only, without the register address.
    pub reg_dis: bool,
    /// `I2C_SLV3_BYTE_SW`: swaps the bytes of each word pair.
    pub byte_sw: bool,
    /// `I2C_SLV3_EN`: enables the transfer at the sample rate.
    pub en: bool,
}

writable_register!(I2cSlv3Ctrl, 0x30);

/// `I2C_SLV4_ADDR` (0x31): bus address of slave 4.
///
/// Slave 4 transfers one byte at a time, through [`I2cSlv4Do`] and [`I2cSlv4Di`].
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv4Addr {
    /// 7-bit bus address of the slave.
    #[bits(7)]
    pub address: u8,
    /// Direction: `true` reads from the slave, `false` writes to it.
    pub read: bool,
}

writable_register!(I2cSlv4Addr, 0x31);

byte_register!(
    /// `I2C_SLV4_REG` (0x32): register of slave 4 to read or write.
    I2cSlv4Reg,
    0x32,
    writable_register
);

byte_register!(
    /// `I2C_SLV4_DO` (0x33): byte to write to slave 4.
    I2cSlv4Do,
    0x33,
    writable_register
);

/// `I2C_SLV4_CTRL` (0x34): transfer setup of slave 4, and the sample rate divider of all slaves.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cSlv4Ctrl {
    /// `I2C_MST_DLY`: slaves with a delay bit in [`I2cMstDelayCtrl`] transfer only every
    /// `1 + value` samples.
    #[bits(5)]
    pub i2c_mst_dly: u8,
    /// `I2C_SLV4_REG_DIS`: transfers data only, without the register address.
    pub reg_dis: bool,
    /// `I2C_SLV4_INT_EN`: raises an interrupt when the transfer is complete.
    pub int_en: bool,
    /// `I2C_SLV4_EN`: starts one transfer. The device clears it when the transfer is complete.
    pub en: bool,
}

writable_register!(I2cSlv4Ctrl, 0x34);

byte_register!(
    /// `I2C_SLV4_DI` (0x35): byte read from slave 4.
    I2cSlv4Di,
    0x35,
    readable_register
);

/// `I2C_MST_STATUS` (0x36): status of the auxiliary I²C master. A read clears the flags.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cMstStatus {
    /// `I2C_SLV0_NACK`: slave 0 did not acknowledge.
    pub i2c_slv0_nack: bool,
    /// `I2C_SLV1_NACK`: slave 1 did not acknowledge.
    pub i2c_slv1_nack: bool,
    /// `I2C_SLV2_NACK`: slave 2 did not acknowledge.
    pub i2c_slv2_nack: bool,
    /// `I2C_SLV3_NACK`: slave 3 did not acknowledge.
    pub i2c_slv3_nack: bool,
    /// `I2C_SLV4_NACK`: slave 4 did not acknowledge.
    pub i2c_slv4_nack: bool,
    /// `I2C_LOST_ARB`: the master lost the bus arbitration.
    pub i2c_lost_arb: bool,
    /// `I2C_SLV4_DONE`: the slave 4 transfer is complete.
    pub i2c_slv4_done: bool,
    /// `PASS_THROUGH`: level of the `FSYNC` pin, as an interrupt source.
    pub pass_through: bool,
}

readable_register!(I2cMstStatus, 0x36);

byte_register!(
    /// `I2C_SLV0_DO` (0x63): byte to write to slave 0.
    I2cSlv0Do,
    0x63,
    writable_register
);

byte_register!(
    /// `I2C_SLV1_DO` (0x64): byte to write to slave 1.
    I2cSlv1Do,
    0x64,
    writable_register
);

byte_register!(
    /// `I2C_SLV2_DO` (0x65): byte to write to slave 2.
    I2cSlv2Do,
    0x65,
    writable_register
);

byte_register!(
    /// `I2C_SLV3_DO` (0x66): byte to write to slave 3.
    I2cSlv3Do,
    0x66,
    writable_register
);

/// `I2C_MST_DELAY_CTRL` (0x67): slaves that transfer at a reduced rate.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct I2cMstDelayCtrl {
    /// `I2C_SLV0_DLY_EN`: slave 0 uses [`I2cSlv4Ctrl::i2c_mst_dly`].
    pub i2c_slv0_dly_en: bool,
    /// `I2C_SLV1_DLY_EN`: slave 1 uses [`I2cSlv4Ctrl::i2c_mst_dly`].
    pub i2c_slv1_dly_en: bool,
    /// `I2C_SLV2_DLY_EN`: slave 2 uses [`I2cSlv4Ctrl::i2c_mst_dly`].
    pub i2c_slv2_dly_en: bool,
    /// `I2C_SLV3_DLY_EN`: slave 3 uses [`I2cSlv4Ctrl::i2c_mst_dly`].
    pub i2c_slv3_dly_en: bool,
    /// `I2C_SLV4_DLY_EN`: slave 4 uses [`I2cSlv4Ctrl::i2c_mst_dly`].
    pub i2c_slv4_dly_en: bool,
    #[bits(2)]
    __: u8,
    /// `DELAY_ES_SHADOW`: delays the shadowing of the external sensor data until all data is
    /// received.
    pub delay_es_shadow: bool,
}

writable_register!(I2cMstDelayCtrl, 0x67);
