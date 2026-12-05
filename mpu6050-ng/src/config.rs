//! Device configuration for [`Mpu6050::init`](crate::Mpu6050::init).

use core::num::NonZeroU32;
use mpu6050_registers::{
    AccelFullScale, ClockSource, DlpfConfig, GyroFullScale, IntEnable, IntPinCfg,
};

/// Settings that [`Mpu6050::init`](crate::Mpu6050::init) writes to the device.
///
/// The [`Default`] gives 100 samples per second with a 44 Hz low-pass filter, ±2 g and
/// ±250 °/s, and a 50 µs high pulse on `INT` for each new sample.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Config {
    /// Clock source. A gyroscope PLL is more stable than the internal oscillator.
    pub clock: ClockSource,
    /// Digital low-pass filter of the accelerometer and gyroscope.
    pub filter: DlpfConfig,
    /// Sample rate divider: sample rate = [`DlpfConfig::gyro_rate_hz`] / (1 + value).
    pub sample_rate_divider: u8,
    /// Gyroscope full-scale range.
    pub gyro_range: GyroFullScale,
    /// Accelerometer full-scale range.
    pub accel_range: AccelFullScale,
    /// Behavior of the `INT` pin, and the I²C bypass to the auxiliary bus.
    pub int_pin: IntPinCfg,
    /// Interrupt sources that drive the `INT` pin.
    pub interrupts: IntEnable,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            clock: ClockSource::PllGyroX,
            filter: DlpfConfig::Hz44,
            sample_rate_divider: 9,
            gyro_range: GyroFullScale::Dps250,
            accel_range: AccelFullScale::G2,
            int_pin: IntPinCfg::new().with_int_rd_clear(true),
            interrupts: IntEnable::new().with_data_rdy_en(true),
        }
    }
}

impl Config {
    /// Sample rate, in Hz.
    #[must_use]
    pub fn sample_rate_hz(&self) -> u32 {
        // 1 + divider is at most 256 and never zero, so the division cannot fail.
        let divisor = NonZeroU32::MIN.saturating_add(u32::from(self.sample_rate_divider));

        self.filter.gyro_rate_hz() / divisor
    }
}
