//! Interrupt pin and interrupt source registers.

use bitfield_struct::bitfield;

/// `INT_PIN_CFG` (0x37): `INT` pin behavior, `FSYNC` interrupt and I²C bypass.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct IntPinCfg {
    #[bits(1)]
    __: u8,
    /// `I2C_BYPASS_EN`: connects `AUX_DA` and `AUX_CL` to the main bus, if the auxiliary I²C
    /// master is off.
    pub i2c_bypass_en: bool,
    /// `FSYNC_INT_EN`: uses the `FSYNC` pin as an interrupt to the host.
    pub fsync_int_en: bool,
    /// `FSYNC_INT_LEVEL`: the `FSYNC` interrupt is active low (`true`) or high (`false`).
    pub fsync_int_level: bool,
    /// `INT_RD_CLEAR`: any read clears the interrupt status (`true`), or only a read of
    /// [`IntStatus`] (`false`).
    pub int_rd_clear: bool,
    /// `LATCH_INT_EN`: `INT` stays active until cleared (`true`), or pulses for 50 µs (`false`).
    pub latch_int_en: bool,
    /// `INT_OPEN`: `INT` is open drain (`true`) or push-pull (`false`).
    pub int_open: bool,
    /// `INT_LEVEL`: `INT` is active low (`true`) or high (`false`).
    pub int_level: bool,
}

writable_register!(IntPinCfg, 0x37);

/// `INT_ENABLE` (0x38): interrupt sources that drive the `INT` pin.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct IntEnable {
    /// `DATA_RDY_EN`: a new sample is in the data registers.
    pub data_rdy_en: bool,
    /// `DMP_INT_EN`: the DMP raises an interrupt. Not in the register map; see
    /// [`BankSel`](crate::BankSel).
    pub dmp_int_en: bool,
    #[bits(1)]
    __: u8,
    /// `I2C_MST_INT_EN`: an interrupt source of the auxiliary I²C master.
    pub i2c_mst_int_en: bool,
    /// `FIFO_OFLOW_EN`: the FIFO overflows.
    pub fifo_oflow_en: bool,
    #[bits(1)]
    __: u8,
    /// `MOT_EN`: motion detection.
    pub mot_en: bool,
    #[bits(1)]
    __: u8,
}

writable_register!(IntEnable, 0x38);

/// `INT_STATUS` (0x3A): interrupts that occurred. A read clears them.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct IntStatus {
    /// `DATA_RDY_INT`: a new sample is in the data registers.
    pub data_rdy_int: bool,
    /// `DMP_INT`: the DMP raised an interrupt. Not in the register map; see
    /// [`BankSel`](crate::BankSel).
    pub dmp_int: bool,
    #[bits(1)]
    __: u8,
    /// `I2C_MST_INT`: an interrupt source of the auxiliary I²C master. See [`I2cMstStatus`](crate::I2cMstStatus).
    pub i2c_mst_int: bool,
    /// `FIFO_OFLOW_INT`: the FIFO overflowed.
    pub fifo_oflow_int: bool,
    #[bits(1)]
    __: u8,
    /// `MOT_INT`: motion was detected.
    pub mot_int: bool,
    #[bits(1)]
    __: u8,
}

readable_register!(IntStatus, 0x3A);
