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
    /// Sets the divider for the sample rate closest to `hz`, and returns that rate.
    ///
    /// The rate is the output rate of [`filter`](Self::filter) (8 kHz without the low-pass
    /// filter, 1 kHz with it) divided by 1 to 256: set the filter first. Rates outside that
    /// range give the nearest end. 0 gives the lowest rate.
    pub fn set_sample_rate_hz(&mut self, hz: u32) -> u32 {
        let base = self.filter.gyro_rate_hz();
        // round(base / hz), with 0 Hz as the largest divisor.
        let divisor = base
            .saturating_add(hz / 2)
            .checked_div(hz)
            .unwrap_or(u32::MAX)
            .clamp(1, 256);
        self.sample_rate_divider = u8::try_from(divisor.saturating_sub(1)).unwrap_or(u8::MAX);

        self.sample_rate_hz()
    }

    /// Sample rate, in Hz.
    #[must_use]
    pub fn sample_rate_hz(&self) -> u32 {
        // 1 + divider is at most 256 and never zero, so the division cannot fail.
        let divisor = NonZeroU32::MIN.saturating_add(u32::from(self.sample_rate_divider));

        self.filter.gyro_rate_hz() / divisor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks the divider and the returned rate for rates inside and outside the range.
    #[test]
    fn sample_rate_setter_picks_the_nearest_divider() {
        let mut config = Config::default();
        let mut rate = |hz: u32| (config.set_sample_rate_hz(hz), config.sample_rate_divider);

        assert_eq!(rate(100), (100, 9));
        assert_eq!(rate(333), (333, 2));
        assert_eq!(rate(5_000), (1_000, 0));
        assert_eq!(rate(0), (3, 255));
        assert_eq!(rate(1), (3, 255));
    }

    /// Checks that the setter uses the 8 kHz output rate without the low-pass filter.
    #[test]
    fn sample_rate_setter_follows_the_filter() {
        let mut config = Config {
            filter: DlpfConfig::Hz260,
            ..Config::default()
        };

        assert_eq!(config.set_sample_rate_hz(100), 100);
        assert_eq!(config.sample_rate_divider, 79);
    }
}
