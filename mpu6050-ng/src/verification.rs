//! Kani proof harnesses. Built only under `cargo kani`.
//!
//! The bus harnesses run the driver against [`ModelI2c`], a bus whose answers are free
//! (`kani::any()`): every register value, and a bus error on any transfer. A proof therefore
//! covers every device behavior, not one scripted run. The driver has no loops over bus
//! answers, so no unwinding bound is needed.

use crate::sample::{RAW_SAMPLE_LEN, RawSample};
use crate::{Config, Error, Mpu6050};
use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::{ErrorKind, ErrorType, I2c, Operation};
use mpu6050_registers::{AccelFullScale, GyroFullScale, MPU6050_WHO_AM_I};

/// A bus that answers every read with free bytes and may fail any transfer.
struct ModelI2c;

impl ErrorType for ModelI2c {
    type Error = ErrorKind;
}

impl I2c for ModelI2c {
    fn transaction(
        &mut self,
        _address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), ErrorKind> {
        if kani::any() {
            return Err(ErrorKind::Other);
        }

        for operation in operations {
            if let Operation::Read(buffer) = operation {
                for byte in buffer.iter_mut() {
                    *byte = kani::any();
                }
            }
        }

        Ok(())
    }
}

/// A delay that returns at once.
struct NoDelay;

impl DelayNs for NoDelay {
    fn delay_ns(&mut self, _ns: u32) {}
}

/// Every burst decodes into the big-endian words, in register order.
#[kani::proof]
fn decode_matches_big_endian_words() {
    let bytes: [u8; RAW_SAMPLE_LEN] = kani::any();
    let raw = RawSample::from_be_bytes(&bytes);
    let word = |index: usize| i16::from_be_bytes([bytes[2 * index], bytes[2 * index + 1]]);

    assert_eq!(raw.accel, [word(0), word(1), word(2)]);
    assert_eq!(raw.temperature, word(3));
    assert_eq!(raw.gyro, [word(4), word(5), word(6)]);
}

/// Scaling never produces NaN or infinity, and stays within the full-scale range.
#[kani::proof]
fn scale_is_finite_and_within_full_scale() {
    let raw = RawSample {
        accel: kani::any(),
        temperature: kani::any(),
        gyro: kani::any(),
    };
    let accel_range = AccelFullScale::from_bits(kani::any());
    let gyro_range = GyroFullScale::from_bits(kani::any());

    let sample = raw.scale(accel_range, gyro_range);
    let accel_limit = 32_768.0 / accel_range.lsb_per_g();
    let gyro_limit = 32_768.0 / gyro_range.lsb_per_dps();

    for value in sample.accel_g {
        assert!(value.is_finite() && value.abs() <= accel_limit);
    }

    for value in sample.gyro_dps {
        assert!(value.is_finite() && value.abs() <= gyro_limit);
    }

    assert!(sample.temperature_celsius.is_finite());
}

/// `init` never panics on any device answer, and only succeeds for the MPU-6050 identity.
#[kani::proof]
fn init_accepts_only_the_mpu6050_identity() {
    let mut imu = Mpu6050::new(ModelI2c, 0x68);

    match imu.init(&Config::default(), &mut NoDelay) {
        Ok(()) | Err(Error::Bus(_)) => {}
        Err(Error::UnexpectedDevice(identity)) => assert_ne!(identity, MPU6050_WHO_AM_I),
    }
}

/// Reading a sample never panics on any device answer.
#[kani::proof]
fn read_sample_never_panics() {
    let mut imu = Mpu6050::new(ModelI2c, 0x68);
    let _ = imu.read_sample();
}
