//! The register-level driver.

use crate::config::Config;
use crate::sample::{RAW_SAMPLE_LEN, RawSample, Sample};
use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::I2c;
use mpu6050_registers::{
    AccelConfig, AccelFullScale, AccelXoutH, GyroConfig, GyroFullScale, IntStatus,
    MPU6050_WHO_AM_I, PwrMgmt1, Register, SmplrtDiv, WhoAmI, WritableRegister,
};

/// Time for a device reset to complete, in milliseconds.
const RESET_MS: u32 = 100;

/// Time for the clock to settle after wake-up, in milliseconds.
const WAKE_UP_MS: u32 = 10;

/// An error of the driver.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    /// The I²C bus reported an error.
    Bus(E),
    /// `WHO_AM_I` holds this value instead of [`MPU6050_WHO_AM_I`]. The device is not an
    /// MPU-6050, or it is a clone with a different identity.
    UnexpectedDevice(u8),
}

impl<E> From<E> for Error<E> {
    fn from(error: E) -> Self {
        Self::Bus(error)
    }
}

/// An MPU-6050 on an I²C bus.
///
/// The driver remembers the ranges of the last [`init`](Self::init), to scale samples. If you
/// change the ranges through [`write`](Self::write), use [`read_raw`](Self::read_raw) and
/// [`RawSample::scale`].
#[derive(Debug)]
pub struct Mpu6050<I> {
    /// The bus.
    i2c: I,
    /// 7-bit device address.
    address: u8,
    /// Accelerometer range for [`read_sample`](Self::read_sample).
    accel_range: AccelFullScale,
    /// Gyroscope range for [`read_sample`](Self::read_sample).
    gyro_range: GyroFullScale,
}

impl<I: I2c> Mpu6050<I> {
    /// Creates a driver for the device at `address`. Does not access the bus.
    ///
    /// The ranges start at the reset values, ±2 g and ±250 °/s.
    pub const fn new(i2c: I, address: u8) -> Self {
        Self {
            i2c,
            address,
            accel_range: AccelFullScale::G2,
            gyro_range: GyroFullScale::Dps250,
        }
    }

    /// Returns the bus.
    pub fn release(self) -> I {
        self.i2c
    }

    /// Reads a register.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if the transfer fails.
    pub fn read<R: Register>(&mut self) -> Result<R, Error<I::Error>> {
        let mut value = [0];
        self.i2c
            .write_read(self.address, &[R::ADDRESS], &mut value)?;

        Ok(R::from(value[0]))
    }

    /// Writes a register.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if the transfer fails.
    pub fn write<R: WritableRegister>(&mut self, value: R) -> Result<(), Error<I::Error>> {
        self.i2c.write(self.address, &[R::ADDRESS, value.into()])?;

        Ok(())
    }

    /// Reads a register, changes it with `change`, and writes it back.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if a transfer fails.
    pub fn modify<R: WritableRegister>(
        &mut self,
        change: impl FnOnce(R) -> R,
    ) -> Result<(), Error<I::Error>> {
        let value = self.read::<R>()?;

        self.write(change(value))
    }

    /// Checks that the device is an MPU-6050.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnexpectedDevice`] if `WHO_AM_I` holds another value, and [`Error::Bus`]
    /// if the transfer fails.
    pub fn verify_identity(&mut self) -> Result<(), Error<I::Error>> {
        match self.read::<WhoAmI>()?.0 {
            MPU6050_WHO_AM_I => Ok(()),
            other => Err(Error::UnexpectedDevice(other)),
        }
    }

    /// Resets all registers and waits until the reset is complete. The device then sleeps.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if the transfer fails.
    pub fn reset(&mut self, delay: &mut impl DelayNs) -> Result<(), Error<I::Error>> {
        // From 0, not from `new()`: the reset value has SLEEP set, and the bring-up writes 0x80.
        self.write(PwrMgmt1::from_bits(0).with_device_reset(true))?;
        delay.delay_ms(RESET_MS);

        self.accel_range = AccelFullScale::G2;
        self.gyro_range = GyroFullScale::Dps250;

        Ok(())
    }

    /// Checks the identity, resets the device, wakes it up and applies `config`.
    ///
    /// Samples start at the configured rate when this returns.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnexpectedDevice`] if the device is not an MPU-6050, before it changes
    /// anything. Returns [`Error::Bus`] if a transfer fails.
    pub fn init(
        &mut self,
        config: &Config,
        delay: &mut impl DelayNs,
    ) -> Result<(), Error<I::Error>> {
        self.verify_identity()?;
        self.reset(delay)?;

        self.write(PwrMgmt1::from_bits(0).with_clksel(config.clock))?;
        delay.delay_ms(WAKE_UP_MS);

        self.apply(config)
    }

    /// Writes the filter, rate, ranges and interrupt settings of `config`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if a transfer fails.
    fn apply(&mut self, config: &Config) -> Result<(), Error<I::Error>> {
        self.write(mpu6050_registers::Config::new().with_dlpf_cfg(config.filter))?;
        self.write(SmplrtDiv(config.sample_rate_divider))?;
        self.write(GyroConfig::new().with_fs_sel(config.gyro_range))?;
        self.write(AccelConfig::new().with_afs_sel(config.accel_range))?;
        self.write(config.int_pin)?;
        self.write(config.interrupts)?;

        self.accel_range = config.accel_range;
        self.gyro_range = config.gyro_range;

        Ok(())
    }

    /// Reads and clears the interrupt status, and tells whether a new sample is ready.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if the transfer fails.
    pub fn data_ready(&mut self) -> Result<bool, Error<I::Error>> {
        Ok(self.read::<IntStatus>()?.data_rdy_int())
    }

    /// Reads the accelerometer, temperature and gyroscope registers in one burst.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if the transfer fails.
    pub fn read_raw(&mut self) -> Result<RawSample, Error<I::Error>> {
        let mut bytes = [0; RAW_SAMPLE_LEN];
        self.i2c
            .write_read(self.address, &[AccelXoutH::ADDRESS], &mut bytes)?;

        Ok(RawSample::from_be_bytes(&bytes))
    }

    /// Reads one sample and converts it with the ranges of the last [`init`](Self::init).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Bus`] if the transfer fails.
    pub fn read_sample(&mut self) -> Result<Sample, Error<I::Error>> {
        Ok(self.read_raw()?.scale(self.accel_range, self.gyro_range))
    }
}
