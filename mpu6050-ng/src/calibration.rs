//! Offset calibration with the hardware offset registers.
//!
//! The device adds the offset registers to its outputs, so a calibrated device reports zero
//! rate at rest and exactly 1 g along the vertical axis. The register map does not list these
//! registers; see [`XaOffsH`](mpu6050_registers::XaOffsH) for the source.
//!
//! A reset sets the gyroscope offsets to 0 and the accelerometer offsets to their factory
//! values, and [`init`](crate::Mpu6050::init) resets the device. Store the [`Offsets`] that
//! [`calibrate`](crate::Mpu6050::calibrate) returns, and write them again after each `init`
//! with [`write_offsets`](crate::Mpu6050::write_offsets).

use crate::sample::Sample;
use mpu6050_registers::{ACCEL_OFFSET_LSB_PER_G, GYRO_OFFSET_LSB_PER_DPS};

/// The values of the hardware offset registers, X, Y, Z.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Offsets {
    /// Accelerometer offsets, at
    /// [`ACCEL_OFFSET_LSB_PER_G`]. Bit 0 is
    /// reserved by the device.
    pub accel: [i16; 3],
    /// Gyroscope offsets, at
    /// [`GYRO_OFFSET_LSB_PER_DPS`].
    pub gyro: [i16; 3],
}

/// The axis that points up, away from the ground, during a calibration. At rest, this axis
/// reads +1 g and the other two read 0 g.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Gravity {
    /// +X points up.
    XUp,
    /// +X points down.
    XDown,
    /// +Y points up.
    YUp,
    /// +Y points down.
    YDown,
    /// +Z points up: the board lies flat, components on top.
    ZUp,
    /// +Z points down: the board lies upside down.
    ZDown,
}

impl Gravity {
    /// Returns the acceleration that the device reads at rest in this orientation, in g.
    #[must_use]
    pub const fn expected_accel_g(self) -> [f32; 3] {
        match self {
            Self::XUp => [1.0, 0.0, 0.0],
            Self::XDown => [-1.0, 0.0, 0.0],
            Self::YUp => [0.0, 1.0, 0.0],
            Self::YDown => [0.0, -1.0, 0.0],
            Self::ZUp => [0.0, 0.0, 1.0],
            Self::ZDown => [0.0, 0.0, -1.0],
        }
    }
}

impl Offsets {
    /// Decodes the six bytes from `XA_OFFS_H` and the six bytes from `XG_OFFS_USRH`.
    pub(crate) fn from_be_bytes(accel: [u8; 6], gyro: [u8; 6]) -> Self {
        Self {
            accel: words(accel),
            gyro: words(gyro),
        }
    }

    /// Returns the register bytes, accelerometer then gyroscope, each big endian.
    pub(crate) fn to_be_bytes(self) -> ([u8; 6], [u8; 6]) {
        (bytes(self.accel), bytes(self.gyro))
    }

    /// Returns these offsets, corrected for a measured error.
    ///
    /// `accel_error_g` and `gyro_error_dps` are the averages at rest minus the expected
    /// values. Each offset moves by the error, converted to the offset register scale, with
    /// the opposite sign. The accelerometer offsets keep their bit 0. Offsets saturate at the
    /// `i16` range; a NaN error leaves the offset unchanged.
    #[must_use]
    pub fn corrected(self, accel_error_g: [f32; 3], gyro_error_dps: [f32; 3]) -> Self {
        let mut corrected = self;

        for (offset, error) in corrected.accel.iter_mut().zip(accel_error_g) {
            let moved = subtract(*offset, error * ACCEL_OFFSET_LSB_PER_G);
            *offset = (moved & !1) | (*offset & 1);
        }

        for (offset, error) in corrected.gyro.iter_mut().zip(gyro_error_dps) {
            *offset = subtract(*offset, error * GYRO_OFFSET_LSB_PER_DPS);
        }

        corrected
    }
}

/// Running sums of the samples of a calibration, in physical units.
#[derive(Debug, Default, Copy, Clone)]
pub(crate) struct Mean {
    /// Sum of the accelerometer samples, in g.
    accel: [f32; 3],
    /// Sum of the gyroscope samples, in °/s.
    gyro: [f32; 3],
}

impl Mean {
    /// Adds one sample.
    pub(crate) fn add(&mut self, sample: &Sample) {
        for (sum, value) in self.accel.iter_mut().zip(sample.accel_g) {
            *sum += value;
        }

        for (sum, value) in self.gyro.iter_mut().zip(sample.gyro_dps) {
            *sum += value;
        }
    }

    /// Returns the errors of the means of `count` samples against `gravity`: accelerometer
    /// in g, gyroscope in °/s.
    pub(crate) fn errors(self, count: u16, gravity: Gravity) -> ([f32; 3], [f32; 3]) {
        let count = f32::from(count);
        let mut accel = self.accel;
        for (value, expected) in accel.iter_mut().zip(gravity.expected_accel_g()) {
            *value = *value / count - expected;
        }

        (accel, self.gyro.map(|sum| sum / count))
    }
}

/// Returns `offset − round(amount)`, saturated at the `i16` range.
fn subtract(offset: i16, amount: f32) -> i16 {
    let moved = i32::from(offset).saturating_sub(round_saturating(amount));
    let clamped = moved.clamp(i32::from(i16::MIN), i32::from(i16::MAX));

    i16::try_from(clamped).unwrap_or(offset)
}

/// Rounds to the nearest integer, half away from zero. Saturates at the `i32` range; NaN
/// gives 0.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    reason = "an f32 to i32 `as` cast saturates and maps NaN to 0: the behavior this function \
              documents. core has no f32::round"
)]
fn round_saturating(value: f32) -> i32 {
    let half = if value < 0.0 { -0.5 } else { 0.5 };

    (value + half) as i32
}

/// Splits six big-endian bytes into three words.
fn words([xh, xl, yh, yl, zh, zl]: [u8; 6]) -> [i16; 3] {
    [
        i16::from_be_bytes([xh, xl]),
        i16::from_be_bytes([yh, yl]),
        i16::from_be_bytes([zh, zl]),
    ]
}

/// Joins three words into six big-endian bytes.
fn bytes([x, y, z]: [i16; 3]) -> [u8; 6] {
    let ([xh, xl], [yh, yl], [zh, zl]) = (x.to_be_bytes(), y.to_be_bytes(), z.to_be_bytes());

    [xh, xl, yh, yl, zh, zl]
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// For any offsets and any errors, NaN and infinity included, the correction never
        /// panics, keeps bit 0 of the accelerometer offsets, and leaves an offset unchanged
        /// for a NaN error.
        #[test]
        fn correction_keeps_bit_zero_for_any_error(
            accel in any::<[i16; 3]>(),
            gyro in any::<[i16; 3]>(),
            accel_error in any::<[f32; 3]>(),
            gyro_error in any::<[f32; 3]>(),
        ) {
            let corrected = Offsets { accel, gyro }.corrected(accel_error, gyro_error);

            for (new, old) in corrected.accel.into_iter().zip(accel) {
                prop_assert_eq!(new & 1, old & 1);
            }

            for ((new, old), error) in corrected.gyro.into_iter().zip(gyro).zip(gyro_error) {
                if error.is_nan() {
                    prop_assert_eq!(new, old);
                }
            }
        }
    }

    /// Checks the rounding, the saturation and NaN.
    #[test]
    fn rounding_saturates() {
        assert_eq!(round_saturating(2.5), 3_i32);
        assert_eq!(round_saturating(-2.5), -3_i32);
        assert_eq!(round_saturating(1e12), i32::MAX);
        assert_eq!(round_saturating(f32::NAN), 0_i32);
        assert_eq!(subtract(i16::MIN, 10.0), i16::MIN);
    }

    /// Checks the conversion to register units and that bit 0 of the accelerometer offsets
    /// stays.
    #[test]
    fn correction_keeps_bit_zero() {
        let offsets = Offsets {
            accel: [1001, 1000, -3],
            gyro: [0, 10, -10],
        };

        let corrected = offsets.corrected([0.01, -0.01, 0.0], [1.0, 0.0, -0.5]);

        // 0.01 g is 20.48 LSB; −20 keeps bit 0 and lands on an even step.
        assert_eq!(corrected.accel, [981, 1020, -3]);
        assert_eq!(corrected.gyro, [-33, 10, 6]);
    }

    /// Checks the byte order of the registers.
    #[test]
    fn bytes_are_big_endian() {
        let offsets = Offsets {
            accel: [0x0102, -2, 0],
            gyro: [0x7F00, 1, -1],
        };

        let (accel, gyro) = offsets.to_be_bytes();

        assert_eq!(accel, [0x01, 0x02, 0xFF, 0xFE, 0, 0]);
        assert_eq!(Offsets::from_be_bytes(accel, gyro), offsets);
    }
}
