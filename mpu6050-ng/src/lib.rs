//! # MPU-6050 driver
//!
//! A `no_std` driver for the InvenSense MPU-6050 accelerometer and gyroscope on I²C, built on
//! [`embedded-hal`] 1.0. Enable the `async` feature for the same driver on
//! [`embedded-hal-async`] in [`asynch`].
//!
//! [`Mpu6050::init`] brings the device up with a [`Config`], and [`Mpu6050::read_sample`]
//! reads one sample in physical units. All registers are available in [`registers`], and
//! [`Mpu6050::read`], [`Mpu6050::write`] and [`Mpu6050::modify`] access them directly.
//!
//! ## Example
//!
//! ```
//! # use core::cell::RefCell;
//! # use mpu6050_sim::{FakeDelay, FakeI2c, Mpu6050Model};
//! use mpu6050_ng::{Config, Mpu6050, registers::DEFAULT_DEVICE_ADDRESS};
//! # let model = RefCell::new(Mpu6050Model::new());
//! # let (i2c, mut delay) = (FakeI2c::new(&model), FakeDelay::new(&model));
//!
//! let mut imu = Mpu6050::new(i2c, DEFAULT_DEVICE_ADDRESS);
//! imu.init(&Config::default(), &mut delay)?;
//! # model.borrow_mut().set_sample([0, 0, 16_384], 0, [0; 3]);
//!
//! if imu.data_ready()? {
//!     let sample = imu.read_sample()?;
//!     assert_eq!(sample.accel_g, [0.0, 0.0, 1.0], "the board lies flat");
//! }
//! # Ok::<(), mpu6050_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! ## Bring-up
//!
//! [`Mpu6050::init`] checks the identity before it writes anything:
//!
//! ```mermaid
//! flowchart LR
//!     who[read WHO_AM_I] -->|0x68| reset[DEVICE_RESET<br/>wait 100 ms]
//!     who -->|other| err[Error::UnexpectedDevice]
//!     reset --> wake[wake up, select clock<br/>wait 10 ms]
//!     wake --> apply[filter, rate, ranges,<br/>INT pin, interrupts]
//!     apply --> run[sampling]
//! ```
//!
//! ## Platforms
//!
//! The driver needs only an I²C bus and a delay provider, through the `embedded-hal` 1.0
//! traits. It does not allocate and does not use atomics, so it runs on every target with
//! `core`, including Cortex-M0+ and RISC-V without atomics. [`RawSample::scale`] uses `f32`,
//! which compiles to software floating point on cores without an FPU.
//!
//! | Platform | Driver | Bus and delay |
//! |----------|--------|---------------|
//! | Bare-metal HALs: `esp-hal`, `stm32f4xx-hal`, `rp2040-hal`, `rp235x-hal`, `nrf-hal`, `atsamd-hal` | [`Mpu6050`] | The HAL's blocking I²C peripheral and delay |
//! | Embassy: `embassy-stm32`, `embassy-rp`, `embassy-nrf`, `esp-hal` in async mode | [`asynch::Mpu6050`] | The async I²C driver and `embassy_time::Delay` |
//! | RTIC | Either | The HAL's types |
//! | Linux, such as a Raspberry Pi: `linux-embedded-hal` | [`Mpu6050`] | `I2cdev` and `Delay` |
//!
//! To share the bus with other devices, pass a bus device from `embedded-hal-bus`
//! (`RefCellDevice`, `CriticalSectionDevice`, `MutexDevice`) or, for the async driver, from
//! `embassy-embedded-hal::shared_bus`. [`Mpu6050::release`] returns the bus.
//!
//! ## Wiring
//!
//! Connect `SDA`, `SCL`, `VCC` and `GND`. The address is
//! [`DEFAULT_DEVICE_ADDRESS`](registers::DEFAULT_DEVICE_ADDRESS) with `AD0` low, and
//! [`ALTERNATIVE_DEVICE_ADDRESS`](registers::ALTERNATIVE_DEVICE_ADDRESS) with `AD0` high.
//! The bus runs at up to 400 kHz. `INT` is optional: with the default [`Config`], it pulses
//! high for each new sample, so an interrupt or `embedded_hal_async::digital::Wait` can
//! replace polling [`Mpu6050::data_ready`].
//!
//! [`embedded-hal`]: https://crates.io/crates/embedded-hal
//! [`embedded-hal-async`]: https://crates.io/crates/embedded-hal-async

#![no_std]
#![forbid(unsafe_code)]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "async")]
#[cfg_attr(docsrs, doc(cfg(feature = "async")))]
pub mod asynch;
mod blocking;
mod config;
mod driver;
mod error;
mod sample;
#[cfg(kani)]
mod verification;

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

pub use blocking::Mpu6050;
pub use config::Config;
pub use error::Error;
pub use mpu6050_registers as registers;
pub use sample::{RawSample, Sample};

/// Time for a device reset to complete, in milliseconds.
const RESET_MS: u32 = 100;

/// Time for the clock to settle after wake-up, in milliseconds.
const WAKE_UP_MS: u32 = 10;
