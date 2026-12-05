//! Power management, reset, user control and identity registers.

use crate::types::{ClockSource, WakeFrequency};
use bitfield_struct::bitfield;

/// `SIGNAL_PATH_RESET` (0x68): resets the analog and digital signal paths of the sensors.
///
/// This does not clear the data registers. Use [`UserCtrl::sig_cond_reset`] for that.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SignalPathReset {
    /// `TEMP_RESET`: resets the temperature sensor signal path.
    pub temp_reset: bool,
    /// `ACCEL_RESET`: resets the accelerometer signal path.
    pub accel_reset: bool,
    /// `GYRO_RESET`: resets the gyroscope signal path.
    pub gyro_reset: bool,
    #[bits(5)]
    __: u8,
}

writable_register!(SignalPathReset, 0x68);

/// `USER_CTRL` (0x6A): FIFO, auxiliary I²C master, DMP and resets.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct UserCtrl {
    /// `SIG_COND_RESET`: resets the signal paths and clears the data registers.
    pub sig_cond_reset: bool,
    /// `I2C_MST_RESET`: resets the auxiliary I²C master. Set it while
    /// [`i2c_mst_en`](Self::i2c_mst_en) is `false`.
    pub i2c_mst_reset: bool,
    /// `FIFO_RESET`: resets the FIFO. Set it while [`fifo_en`](Self::fifo_en) is `false`.
    pub fifo_reset: bool,
    /// `DMP_RESET`: resets the DMP. Not in the register map; see [`BankSel`](crate::BankSel).
    pub dmp_reset: bool,
    /// `I2C_IF_DIS`: MPU-6000 only, selects SPI. Always `false` on the MPU-6050.
    pub i2c_if_dis: bool,
    /// `I2C_MST_EN`: enables the auxiliary I²C master. Otherwise, the auxiliary bus follows
    /// [`IntPinCfg::i2c_bypass_en`](crate::IntPinCfg::i2c_bypass_en).
    pub i2c_mst_en: bool,
    /// `FIFO_EN`: enables the FIFO.
    pub fifo_en: bool,
    /// `DMP_EN`: runs the DMP. Not in the register map; see [`BankSel`](crate::BankSel).
    pub dmp_en: bool,
}

writable_register!(UserCtrl, 0x6A);

/// `PWR_MGMT_1` (0x6B): clock source, sleep and reset. The device starts in sleep mode
/// (`0x40`).
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PwrMgmt1 {
    /// `CLKSEL`: clock source.
    #[bits(3)]
    pub clksel: ClockSource,
    /// `TEMP_DIS`: turns off the temperature sensor.
    pub temp_dis: bool,
    #[bits(1)]
    __: u8,
    /// `CYCLE`: with [`sleep`](Self::sleep) `false`, wakes up at
    /// [`PwrMgmt2::lp_wake_ctrl`] for one accelerometer sample, then sleeps again.
    pub cycle: bool,
    /// `SLEEP`: sleep mode. Set after power-up and after a reset.
    #[bits(1, default = true)]
    pub sleep: bool,
    /// `DEVICE_RESET`: resets all registers to their default values. The device clears this
    /// bit when the reset is complete.
    pub device_reset: bool,
}

writable_register!(PwrMgmt1, 0x6B);

/// `PWR_MGMT_2` (0x6C): standby of single axes, and the wake-up rate of the low-power mode.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct PwrMgmt2 {
    /// `STBY_ZG`: gyroscope Z axis in standby.
    pub stby_zg: bool,
    /// `STBY_YG`: gyroscope Y axis in standby.
    pub stby_yg: bool,
    /// `STBY_XG`: gyroscope X axis in standby. If the X gyroscope is the clock source, the
    /// clock changes to the internal oscillator.
    pub stby_xg: bool,
    /// `STBY_ZA`: accelerometer Z axis in standby.
    pub stby_za: bool,
    /// `STBY_YA`: accelerometer Y axis in standby.
    pub stby_ya: bool,
    /// `STBY_XA`: accelerometer X axis in standby.
    pub stby_xa: bool,
    /// `LP_WAKE_CTRL`: wake-up rate with [`PwrMgmt1::cycle`].
    #[bits(2)]
    pub lp_wake_ctrl: WakeFrequency,
}

writable_register!(PwrMgmt2, 0x6C);

byte_register!(
    /// `WHO_AM_I` (0x75): bits 6 to 1 of the I²C address. Reads
    /// [`MPU6050_WHO_AM_I`](crate::MPU6050_WHO_AM_I), whatever the `AD0` pin level is.
    WhoAmI,
    0x75,
    readable_register
);
