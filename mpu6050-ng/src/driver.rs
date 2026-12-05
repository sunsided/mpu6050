//! The driver body, shared by the blocking and the async driver.
//!
//! [`define_driver!`] expands once with plain functions and once with `async` functions, and
//! inserts `.await` after every bus access and delay.

/// Defines the driver struct with its methods.
///
/// `$i2c` and `$delay` are the bus and delay traits, `$doc` is the struct documentation,
/// `$($async)?` is empty or `async`, and `$($await)*` is empty or `.await`.
macro_rules! define_driver {
    ($i2c:path, $delay:path, $doc:literal, [$($async:tt)?], [$($await:tt)*]) => {
        use $crate::config::Config;
        use $crate::sample::{RAW_SAMPLE_LEN, RawSample, Sample};
        use $crate::{Error, RESET_MS, WAKE_UP_MS};
        use mpu6050_registers::{
            AccelConfig, AccelFullScale, AccelXoutH, GyroConfig, GyroFullScale, IntStatus,
            MPU6050_WHO_AM_I, PwrMgmt1, Register, SmplrtDiv, WhoAmI, WritableRegister,
        };

        #[doc = $doc]
        ///
        /// The driver remembers the ranges of the last [`init`](Self::init), to scale samples.
        /// If you change the ranges through [`write`](Self::write), use
        /// [`read_raw`](Self::read_raw) and [`RawSample::scale`].
        #[derive(Debug)]
        pub struct Mpu6050<I> {
            /// The bus.
            i2c: I,
            /// The 7-bit device address.
            address: u8,
            /// Accelerometer range for [`read_sample`](Self::read_sample).
            accel_range: AccelFullScale,
            /// Gyroscope range for [`read_sample`](Self::read_sample).
            gyro_range: GyroFullScale,
        }

        impl<I> Mpu6050<I> {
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

            /// Consumes the driver and returns the bus.
            pub fn release(self) -> I {
                self.i2c
            }

            /// Returns the 7-bit device address.
            pub const fn address(&self) -> u8 {
                self.address
            }
        }

        impl<I: $i2c> Mpu6050<I> {
            /// Reads a register.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn read<R: Register>(&mut self) -> Result<R, Error<I::Error>> {
                let mut value = [0];
                self.i2c.write_read(self.address, &[R::ADDRESS], &mut value) $($await)* ?;

                Ok(R::from(value[0]))
            }

            /// Writes a register.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn write<R: WritableRegister>(&mut self, value: R) -> Result<(), Error<I::Error>> {
                self.i2c.write(self.address, &[R::ADDRESS, value.into()]) $($await)* ?;

                Ok(())
            }

            /// Reads a register, changes it with `change`, and writes it back.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn modify<R: WritableRegister>(
                &mut self,
                change: impl FnOnce(R) -> R,
            ) -> Result<(), Error<I::Error>> {
                let value = self.read::<R>() $($await)* ?;

                self.write(change(value)) $($await)*
            }

            /// Checks that the device is an MPU-6050.
            ///
            /// # Errors
            ///
            /// Returns [`Error::UnexpectedDevice`] if `WHO_AM_I` holds another value, and
            /// [`Error::Bus`] if the transfer fails.
            pub $($async)? fn verify_identity(&mut self) -> Result<(), Error<I::Error>> {
                match self.read::<WhoAmI>() $($await)* ?.0 {
                    MPU6050_WHO_AM_I => Ok(()),
                    other => Err(Error::UnexpectedDevice(other)),
                }
            }

            /// Resets all registers and waits 100 ms for the reset to complete. The device
            /// then sleeps.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn reset<D: $delay>(&mut self, delay: &mut D) -> Result<(), Error<I::Error>> {
                // From 0, not from `new()`: the reset value has SLEEP set, and the bring-up writes 0x80.
                self.write(PwrMgmt1::from_bits(0).with_device_reset(true)) $($await)* ?;
                delay.delay_ms(RESET_MS) $($await)*;

                self.accel_range = AccelFullScale::G2;
                self.gyro_range = GyroFullScale::Dps250;

                Ok(())
            }

            /// Checks the identity, resets the device, wakes it up and applies `config`.
            ///
            /// Takes about 110 ms. Samples start at the configured rate when this returns.
            ///
            /// # Errors
            ///
            /// - [`Error::UnexpectedDevice`] if the device is not an MPU-6050. Nothing was
            ///   written then.
            /// - [`Error::Bus`] if a transfer fails.
            pub $($async)? fn init<D: $delay>(
                &mut self,
                config: &Config,
                delay: &mut D,
            ) -> Result<(), Error<I::Error>> {
                self.verify_identity() $($await)* ?;
                self.reset(delay) $($await)* ?;

                self.write(PwrMgmt1::from_bits(0).with_clksel(config.clock)) $($await)* ?;
                delay.delay_ms(WAKE_UP_MS) $($await)*;

                self.apply(config) $($await)*
            }

            /// Writes the filter, rate, ranges and interrupt settings of `config`.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            $($async)? fn apply(&mut self, config: &Config) -> Result<(), Error<I::Error>> {
                self.write(mpu6050_registers::Config::new().with_dlpf_cfg(config.filter)) $($await)* ?;
                self.write(SmplrtDiv(config.sample_rate_divider)) $($await)* ?;
                self.write(GyroConfig::new().with_fs_sel(config.gyro_range)) $($await)* ?;
                self.write(AccelConfig::new().with_afs_sel(config.accel_range)) $($await)* ?;
                self.write(config.int_pin) $($await)* ?;
                self.write(config.interrupts) $($await)* ?;

                self.accel_range = config.accel_range;
                self.gyro_range = config.gyro_range;

                Ok(())
            }

            /// Reads and clears the interrupt status, and tells whether a new sample is ready.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn data_ready(&mut self) -> Result<bool, Error<I::Error>> {
                Ok(self.read::<IntStatus>() $($await)* ?.data_rdy_int())
            }

            /// Reads the accelerometer, temperature and gyroscope registers in one burst.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn read_raw(&mut self) -> Result<RawSample, Error<I::Error>> {
                let mut bytes = [0; RAW_SAMPLE_LEN];
                self.i2c.write_read(self.address, &[AccelXoutH::ADDRESS], &mut bytes) $($await)* ?;

                Ok(RawSample::from_be_bytes(&bytes))
            }

            /// Reads one sample and converts it with the ranges of the last [`init`](Self::init).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn read_sample(&mut self) -> Result<Sample, Error<I::Error>> {
                Ok(self.read_raw() $($await)* ?.scale(self.accel_range, self.gyro_range))
            }
        }
    };
}

pub(crate) use define_driver;
