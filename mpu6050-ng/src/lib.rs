//! # MPU-6050 and MPU-6000 driver
//!
//! A `no_std` driver for the InvenSense MPU-6050 and MPU-6000 accelerometers and gyroscopes,
//! built on [`embedded-hal`] 1.0. The MPU-6050 uses I²C ([`Mpu6050::new`]); the MPU-6000
//! uses I²C or SPI ([`Mpu6050::new_spi`]). Enable the `async` feature for the same driver on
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
//! ## FIFO
//!
//! At high sample rates, the host cannot read every sample in time. The 1024-byte FIFO
//! collects them: [`Mpu6050::fifo_start`] selects the sources, and [`Mpu6050::fifo_read`]
//! returns whole packets. A full FIFO loses data and the packet boundaries with it, so
//! [`fifo_read`](Mpu6050::fifo_read) then fails with [`Error::FifoOverflow`] until the next
//! [`fifo_start`](Mpu6050::fifo_start).
//!
//! ```
//! # use core::cell::RefCell;
//! # use mpu6050_sim::{FakeDelay, FakeI2c, Mpu6050Model};
//! use mpu6050_ng::{Config, Error, FifoConfig, Mpu6050, RawSample};
//! # let model = RefCell::new(Mpu6050Model::new());
//! # let (i2c, mut delay) = (FakeI2c::new(&model), FakeDelay::new(&model));
//! # let mut imu = Mpu6050::new(i2c, 0x68);
//! # imu.init(&Config::default(), &mut delay)?;
//!
//! imu.fifo_start(FifoConfig::ACCEL_GYRO)?;
//! # model.borrow_mut().set_sample([0, 0, 16_384], 0, [0; 3]);
//! let mut batch = [RawSample::default(); 16];
//! match imu.fifo_read(&mut batch) {
//!     Ok(count) => {
//!         for raw in &batch[..count] {
//!             let sample = imu.scale(raw);
//!         }
//!     }
//!     Err(Error::FifoOverflow) => imu.fifo_start(FifoConfig::ACCEL_GYRO)?,
//!     Err(error) => return Err(error),
//! }
//! # Ok::<(), mpu6050_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! ## Calibration
//!
//! [`Mpu6050::calibrate`] measures the error at rest and writes the hardware offset
//! registers, so the device itself reports 0 °/s and exactly 1 g along the vertical axis.
//! A reset clears the offsets: keep the returned [`Offsets`] and write them with
//! [`Mpu6050::write_offsets`] after each [`init`](Mpu6050::init).
//!
//! ```
//! # use core::cell::RefCell;
//! # use mpu6050_sim::{FakeDelay, FakeI2c, Mpu6050Model};
//! use core::num::NonZeroU16;
//! use mpu6050_ng::{Config, Gravity, Mpu6050};
//! # let model = RefCell::new(Mpu6050Model::new());
//! # let (i2c, mut delay) = (FakeI2c::new(&model), FakeDelay::new(&model));
//! # let mut imu = Mpu6050::new(i2c, 0x68);
//!
//! imu.init(&Config::default(), &mut delay)?;
//! let samples = NonZeroU16::new(500).expect("not zero");
//! let offsets = imu.calibrate(Gravity::ZUp, samples, &mut delay)?;
//! // Later, after the next `init`:
//! imu.write_offsets(&offsets)?;
//! # Ok::<(), mpu6050_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! ```
//!
//! ## Self-test
//!
//! [`Mpu6050::self_test`] moves the proof masses of all axes electrically and compares the
//! responses with the factory trim of the device. [`SelfTestReport::passed`] with
//! [`SELF_TEST_TOLERANCE_PERCENT`] applies the limit of the product specification. Run it at
//! start-up, with the device at rest, to detect a damaged sensor.
//!
//! ## Interrupts and low power
//!
//! [`Mpu6050::interrupt_status`] reads all interrupt flags at once; a read clears them.
//! [`Mpu6050::enable_motion_interrupt`] reports motion above a threshold, and
//! [`Mpu6050::enter_cycle_mode`] turns the gyroscopes off and samples the accelerometer at
//! 1.25 to 40 Hz, at 10 to 140 µA (product specification). Together, they wake the host on
//! motion.
//!
//! ## Digital Motion Processor
//!
//! [`Mpu6050::load_dmp_program`], [`Mpu6050::read_dmp_memory`] and
//! [`Mpu6050::write_dmp_memory`] give access to the DMP, and [`Mpu6050::fifo_read_bytes`]
//! reads its FIFO packets. The crate ships no DMP program; see [`dmp`].
//!
//! ## Platforms
//!
//! The driver needs only an I²C or SPI bus and a delay provider, through the `embedded-hal`
//! 1.0 traits. It does not allocate and does not use atomics, so it runs on every target with
//! `core`, including Cortex-M0+ and RISC-V without atomics. [`RawSample::scale`] uses `f32`,
//! which compiles to software floating point on cores without an FPU.
//!
//! | Platform | Driver | Bus and delay |
//! |----------|--------|---------------|
//! | Bare-metal HALs: `esp-hal`, `stm32f4xx-hal`, `rp2040-hal`, `rp235x-hal`, `nrf-hal`, `atsamd-hal` | [`Mpu6050`] | The HAL's blocking I²C or SPI peripheral and delay |
//! | Embassy: `embassy-stm32`, `embassy-rp`, `embassy-nrf`, `esp-hal` in async mode | [`asynch::Mpu6050`] | The async I²C or SPI driver and `embassy_time::Delay` |
//! | RTIC | Either | The HAL's types |
//! | Linux, such as a Raspberry Pi: `linux-embedded-hal` | [`Mpu6050`] | `I2cdev` and `Delay` |
//!
//! To share the bus with other devices, pass a bus device from `embedded-hal-bus`
//! (`RefCellDevice`, `CriticalSectionDevice`, `MutexDevice`) or, for the async driver, from
//! `embassy-embedded-hal::shared_bus`. On SPI, the `SpiDevice` owns the chip select, so a
//! shared SPI bus works the same way. [`Mpu6050::release`] returns the bus.
//!
//! ## Wiring
//!
//! ### I²C (MPU-6050, MPU-6000)
//!
//! Connect `SDA`, `SCL`, `VCC` and `GND`. The address is
//! [`DEFAULT_DEVICE_ADDRESS`](registers::DEFAULT_DEVICE_ADDRESS) with `AD0` low, and
//! [`ALTERNATIVE_DEVICE_ADDRESS`](registers::ALTERNATIVE_DEVICE_ADDRESS) with `AD0` high.
//! The bus runs at up to 400 kHz. `INT` is optional: with the default [`Config`], it pulses
//! high for each new sample, so an interrupt or `embedded_hal_async::digital::Wait` can
//! replace polling [`Mpu6050::data_ready`].
//!
//! ### SPI (MPU-6000)
//!
//! Connect `SCLK`, `SDI` (MOSI), `SDO` (MISO), `/CS`, `VCC` and `GND`. Set up the bus as
//! [`SpiInterface`] describes: mode 0 or 3, at up to 1 MHz.
//!
//! ```
//! # use core::cell::RefCell;
//! # use mpu6050_sim::{FakeDelay, FakeSpi, Mpu6050Model};
//! use mpu6050_ng::{Config, Mpu6050};
//! # let model = RefCell::new(Mpu6050Model::new());
//! # let (spi, mut delay) = (FakeSpi::new(&model), FakeDelay::new(&model));
//!
//! // `spi` is an `embedded_hal::spi::SpiDevice`, for example an `ExclusiveDevice` from
//! // `embedded-hal-bus` with the chip select pin.
//! let mut imu = Mpu6050::new_spi(spi);
//! imu.init(&Config::default(), &mut delay)?;
//! # Ok::<(), mpu6050_ng::Error<embedded_hal::spi::ErrorKind>>(())
//! ```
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
mod calibration;
mod config;
pub mod dmp;
mod driver;
mod error;
mod fifo;
mod interface;
mod sample;
mod self_test;
#[cfg(kani)]
mod verification;

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

pub use blocking::{Interface, Mpu6050};
pub use calibration::{Gravity, Offsets};
pub use config::Config;
pub use error::Error;
pub use fifo::{FIFO_SIZE, FifoConfig};
pub use interface::{I2cInterface, SpiInterface};
pub use mpu6050_registers as registers;
pub use sample::{RawSample, Sample};
pub use self_test::{SELF_TEST_TOLERANCE_PERCENT, SelfTestReport};

/// Time for a device reset to complete, in milliseconds.
const RESET_MS: u32 = 100;

/// Time for the clock to settle after wake-up, in milliseconds.
const WAKE_UP_MS: u32 = 10;

/// Start-up time of the gyroscopes, in milliseconds (product specification).
const GYRO_START_UP_MS: u32 = 30;
