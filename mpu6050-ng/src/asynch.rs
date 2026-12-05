//! Async driver on `embedded-hal-async`, for Embassy and other async executors.
//!
//! Mirrors the blocking [`Mpu6050`](crate::Mpu6050). Both are generated from the same source.
//!
//! ```
//! # use core::cell::RefCell;
//! # use mpu6050_sim::{FakeDelay, FakeI2c, Mpu6050Model};
//! use mpu6050_ng::asynch::Mpu6050;
//! use mpu6050_ng::{Config, registers::DEFAULT_DEVICE_ADDRESS};
//! # let model = RefCell::new(Mpu6050Model::new());
//! # let (i2c, mut delay) = (FakeI2c::new(&model), FakeDelay::new(&model));
//! # embassy_futures::block_on(async {
//!
//! // With Embassy: an `embassy_*::i2c::I2c` in async mode and `embassy_time::Delay`.
//! let mut imu = Mpu6050::new(i2c, DEFAULT_DEVICE_ADDRESS);
//! imu.init(&Config::default(), &mut delay).await?;
//! let sample = imu.read_sample().await?;
//! # Ok::<(), mpu6050_ng::Error<embedded_hal::i2c::ErrorKind>>(())
//! # }).unwrap();
//! ```
//!
//! ## Cancellation
//!
//! Every method is safe to drop between bus transfers. A dropped [`Mpu6050::init`] leaves
//! the device partly configured: call it again.

crate::driver::define_driver!(
    embedded_hal_async::i2c::I2c,
    embedded_hal_async::spi::SpiDevice,
    embedded_hal_async::delay::DelayNs,
    "Async MPU-6050 and MPU-6000 driver on an [`embedded_hal_async::i2c::I2c`] or \
     [`embedded_hal_async::spi::SpiDevice`] bus.",
    [#[expect(
        async_fn_in_trait,
        reason = "the trait is sealed, and the driver futures are Send when the bus is"
    )]],
    [async],
    [.await]
);
