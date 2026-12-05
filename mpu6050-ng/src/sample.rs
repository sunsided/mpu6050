//! Sensor samples, raw and in physical units.

use mpu6050_registers::{
    AccelFullScale, GyroFullScale, TEMPERATURE_LSB_PER_CELSIUS, TEMPERATURE_OFFSET_CELSIUS,
};

/// Number of bytes from `ACCEL_XOUT_H` to `GYRO_ZOUT_L`.
pub(crate) const RAW_SAMPLE_LEN: usize = 14;

/// One sample as the device reports it, in LSB. Axes are in X, Y, Z order.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct RawSample {
    /// Accelerometer.
    pub accel: [i16; 3],
    /// Temperature sensor.
    pub temperature: i16,
    /// Gyroscope.
    pub gyro: [i16; 3],
}

impl RawSample {
    /// Decodes the 14 data register bytes, which hold big-endian values.
    pub(crate) fn from_be_bytes(bytes: &[u8; RAW_SAMPLE_LEN]) -> Self {
        let [ax, ay, az, temperature, gx, gy, gz] = words(bytes);

        Self {
            accel: [ax, ay, az],
            temperature,
            gyro: [gx, gy, gz],
        }
    }

    /// Converts the sample into physical units for the given ranges.
    #[must_use]
    pub fn scale(&self, accel_range: AccelFullScale, gyro_range: GyroFullScale) -> Sample {
        let accel_lsb = accel_range.lsb_per_g();
        let gyro_lsb = gyro_range.lsb_per_dps();

        Sample {
            accel_g: self.accel.map(|value| f32::from(value) / accel_lsb),
            temperature_celsius: f32::from(self.temperature) / TEMPERATURE_LSB_PER_CELSIUS
                + TEMPERATURE_OFFSET_CELSIUS,
            gyro_dps: self.gyro.map(|value| f32::from(value) / gyro_lsb),
        }
    }
}

/// Splits the data registers into their seven big-endian words, in register order.
fn words(bytes: &[u8; RAW_SAMPLE_LEN]) -> [i16; RAW_SAMPLE_LEN / 2] {
    let mut words = [0_i16; RAW_SAMPLE_LEN / 2];
    for (word, pair) in words.iter_mut().zip(bytes.chunks_exact(2)) {
        // Always matches: `chunks_exact(2)` yields pairs only.
        if let [high, low] = *pair {
            *word = i16::from_be_bytes([high, low]);
        }
    }

    words
}

/// One sample in physical units. Axes are in X, Y, Z order.
#[derive(Debug, Default, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Sample {
    /// Acceleration, in g (9.81 m/s²). At rest, this is the reaction to gravity: +1 g points up.
    pub accel_g: [f32; 3],
    /// Die temperature, in °C.
    pub temperature_celsius: f32,
    /// Angular rate, in °/s.
    pub gyro_dps: [f32; 3],
}
