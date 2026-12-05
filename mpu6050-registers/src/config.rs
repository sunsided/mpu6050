//! Self-test, sample rate, filter, range and motion detection registers.

use crate::types::{AccelFullScale, DlpfConfig, ExtSync, GyroFullScale};
use bitfield_struct::bitfield;

/// `SELF_TEST_X` (0x0D): factory self-test values of the X axes.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SelfTestX {
    /// `XG_TEST[4:0]`: gyroscope self-test value.
    #[bits(5)]
    pub xg_test: u8,
    /// `XA_TEST[4:2]`: upper bits of the accelerometer self-test value. The lower bits are in
    /// [`SelfTestA`].
    #[bits(3)]
    pub xa_test_high: u8,
}

writable_register!(SelfTestX, 0x0D);

/// `SELF_TEST_Y` (0x0E): factory self-test values of the Y axes.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SelfTestY {
    /// `YG_TEST[4:0]`: gyroscope self-test value.
    #[bits(5)]
    pub yg_test: u8,
    /// `YA_TEST[4:2]`: upper bits of the accelerometer self-test value. The lower bits are in
    /// [`SelfTestA`].
    #[bits(3)]
    pub ya_test_high: u8,
}

writable_register!(SelfTestY, 0x0E);

/// `SELF_TEST_Z` (0x0F): factory self-test values of the Z axes.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SelfTestZ {
    /// `ZG_TEST[4:0]`: gyroscope self-test value.
    #[bits(5)]
    pub zg_test: u8,
    /// `ZA_TEST[4:2]`: upper bits of the accelerometer self-test value. The lower bits are in
    /// [`SelfTestA`].
    #[bits(3)]
    pub za_test_high: u8,
}

writable_register!(SelfTestZ, 0x0F);

/// `SELF_TEST_A` (0x10): lower bits of the accelerometer self-test values.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SelfTestA {
    /// `ZA_TEST[1:0]`.
    #[bits(2)]
    pub za_test_low: u8,
    /// `YA_TEST[1:0]`.
    #[bits(2)]
    pub ya_test_low: u8,
    /// `XA_TEST[1:0]`.
    #[bits(2)]
    pub xa_test_low: u8,
    #[bits(2)]
    __: u8,
}

writable_register!(SelfTestA, 0x10);

byte_register!(
    /// `SMPLRT_DIV` (0x19): sample rate divider.
    ///
    /// Sample rate = gyroscope output rate / (1 + value). See [`DlpfConfig::gyro_rate_hz`].
    /// The sample rate sets the rate of the data registers, the FIFO and the data-ready interrupt.
    SmplrtDiv,
    0x19,
    writable_register
);

/// `CONFIG` (0x1A): `FSYNC` sampling and digital low-pass filter.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Config {
    /// `DLPF_CFG`: low-pass filter of the accelerometer and gyroscope.
    #[bits(3)]
    pub dlpf_cfg: DlpfConfig,
    /// `EXT_SYNC_SET`: data register that receives the `FSYNC` pin level.
    #[bits(3)]
    pub ext_sync_set: ExtSync,
    #[bits(2)]
    __: u8,
}

writable_register!(Config, 0x1A);

/// `GYRO_CONFIG` (0x1B): gyroscope self-test and range.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct GyroConfig {
    #[bits(3)]
    __: u8,
    /// `FS_SEL`: full-scale range.
    #[bits(2)]
    pub fs_sel: GyroFullScale,
    /// `ZG_ST`: starts the Z axis self-test.
    pub zg_st: bool,
    /// `YG_ST`: starts the Y axis self-test.
    pub yg_st: bool,
    /// `XG_ST`: starts the X axis self-test.
    pub xg_st: bool,
}

writable_register!(GyroConfig, 0x1B);

/// `ACCEL_CONFIG` (0x1C): accelerometer self-test and range.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct AccelConfig {
    #[bits(3)]
    __: u8,
    /// `AFS_SEL`: full-scale range.
    #[bits(2)]
    pub afs_sel: AccelFullScale,
    /// `ZA_ST`: starts the Z axis self-test.
    pub za_st: bool,
    /// `YA_ST`: starts the Y axis self-test.
    pub ya_st: bool,
    /// `XA_ST`: starts the X axis self-test.
    pub xa_st: bool,
}

writable_register!(AccelConfig, 0x1C);

byte_register!(
    /// `MOT_THR` (0x1F): motion detection threshold, in steps of 2 mg.
    ///
    /// Motion is detected when the absolute value of any accelerometer axis is above the
    /// threshold. See the product specification, section 8.
    MotThr,
    0x1F,
    writable_register
);

/// `MOT_DETECT_CTRL` (0x69): accelerometer wake-up delay for motion detection.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MotDetectCtrl {
    #[bits(4)]
    __: u8,
    /// `ACCEL_ON_DELAY`: delay added to the 4 ms wake-up delay, in ms (0 to 3).
    #[bits(2)]
    pub accel_on_delay: u8,
    #[bits(2)]
    __: u8,
}

writable_register!(MotDetectCtrl, 0x69);
