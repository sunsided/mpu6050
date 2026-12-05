//! # MPU-6050 driver
//!
//! A blocking [`embedded-hal`](embedded_hal) 1.0 driver for the MPU-6050 accelerometer and
//! gyroscope on I²C. [`Mpu6050::init`] brings the device up with a [`Config`], and
//! [`Mpu6050::read_sample`] reads one sample in physical units.
//!
//! All registers are available in [`registers`], and [`Mpu6050::read`], [`Mpu6050::write`] and
//! [`Mpu6050::modify`] access them directly.
//!
//! ```no_run
//! # fn example<I: embedded_hal::i2c::I2c>(i2c: I, delay: &mut impl embedded_hal::delay::DelayNs) -> Result<(), mpu6050_ng::Error<I::Error>> {
//! use mpu6050_ng::{Config, Mpu6050};
//!
//! let mut imu = Mpu6050::new(i2c, mpu6050_ng::registers::DEFAULT_DEVICE_ADDRESS);
//! imu.init(&Config::default(), delay)?;
//!
//! if imu.data_ready()? {
//!     let sample = imu.read_sample()?;
//!     let [_x, _y, z] = sample.accel_g;
//!     assert!(z > 0.5, "the board lies flat");
//! }
//! # Ok(())
//! # }
//! ```

#![no_std]
#![forbid(unsafe_code)]

mod config;
mod driver;
mod sample;

pub use config::Config;
pub use driver::{Error, Mpu6050};
pub use mpu6050_registers as registers;
pub use sample::{RawSample, Sample};
