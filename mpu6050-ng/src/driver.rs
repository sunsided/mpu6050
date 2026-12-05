//! The driver body, shared by the blocking and the async driver.
//!
//! [`define_driver!`] expands once with plain functions and once with `async` functions, and
//! inserts `.await` after every bus access and delay.

/// Defines the bus interface trait, its implementations, and the driver struct with its
/// methods.
///
/// `$i2c`, `$spi` and `$delay` are the bus and delay traits, `$doc` is the struct
/// documentation, `$trait_attr` are attributes of the interface trait, `$($async)?` is empty
/// or `async`, and `$($await)*` is empty or `.await`.
macro_rules! define_driver {
    (
        $i2c:path,
        $spi:path,
        $delay:path,
        $doc:literal,
        [$(#[$trait_attr:meta])*],
        [$($async:tt)?],
        [$($await:tt)*]
    ) => {
        use $crate::config::Config;
        use $crate::interface::{I2cInterface, SPI_READ, SpiInterface, sealed::Sealed};
        use $crate::sample::{RAW_SAMPLE_LEN, RawSample, Sample};
        use $crate::{Error, RESET_MS, WAKE_UP_MS};
        use embedded_hal::spi::Operation;
        use mpu6050_registers::{
            AccelConfig, AccelFullScale, AccelXoutH, GyroConfig, GyroFullScale, IntStatus,
            MPU6050_WHO_AM_I, PwrMgmt1, Register, SignalPathReset, SmplrtDiv, UserCtrl, WhoAmI,
            WritableRegister,
        };

        /// Register access over a bus: [`I2cInterface`] or [`SpiInterface`].
        ///
        /// The trait is sealed. Use it as a bound, to write code for both buses.
        $(#[$trait_attr])*
        pub trait Interface: Sealed {
            /// The error type of the bus.
            type Error;

            /// `true` for SPI. On SPI, a reset also resets the signal paths and turns off
            /// the I²C interface of the MPU-6000.
            const IS_SPI: bool;

            /// Reads consecutive registers from `start` on into `buffer`, in one transfer.
            ///
            /// # Errors
            ///
            /// Returns the bus error if the transfer fails.
            $($async)? fn read_registers(&mut self, start: u8, buffer: &mut [u8]) -> Result<(), Self::Error>;

            /// Writes one register.
            ///
            /// # Errors
            ///
            /// Returns the bus error if the transfer fails.
            $($async)? fn write_register(&mut self, register: u8, value: u8) -> Result<(), Self::Error>;
        }

        impl<I: $i2c> Interface for I2cInterface<I> {
            type Error = I::Error;

            const IS_SPI: bool = false;

            $($async)? fn read_registers(&mut self, start: u8, buffer: &mut [u8]) -> Result<(), Self::Error> {
                self.i2c.write_read(self.address, &[start], buffer) $($await)*
            }

            $($async)? fn write_register(&mut self, register: u8, value: u8) -> Result<(), Self::Error> {
                self.i2c.write(self.address, &[register, value]) $($await)*
            }
        }

        impl<S: $spi> Interface for SpiInterface<S> {
            type Error = S::Error;

            const IS_SPI: bool = true;

            $($async)? fn read_registers(&mut self, start: u8, buffer: &mut [u8]) -> Result<(), Self::Error> {
                self.spi
                    .transaction(&mut [Operation::Write(&[start | SPI_READ]), Operation::Read(buffer)])
                    $($await)*
            }

            $($async)? fn write_register(&mut self, register: u8, value: u8) -> Result<(), Self::Error> {
                self.spi.write(&[register & !SPI_READ, value]) $($await)*
            }
        }

        #[doc = $doc]
        ///
        /// `B` is the bus: [`I2cInterface`] from [`new`](Mpu6050::new) (MPU-6050 or
        /// MPU-6000), or [`SpiInterface`] from [`new_spi`](Mpu6050::new_spi) (MPU-6000).
        ///
        /// The driver remembers the ranges of the last [`init`](Self::init), to scale samples.
        /// If you change the ranges through [`write`](Self::write), use
        /// [`read_raw`](Self::read_raw) and [`RawSample::scale`].
        #[derive(Debug)]
        pub struct Mpu6050<B> {
            /// The bus adapter.
            bus: B,
            /// Accelerometer range for [`read_sample`](Self::read_sample).
            accel_range: AccelFullScale,
            /// Gyroscope range for [`read_sample`](Self::read_sample).
            gyro_range: GyroFullScale,
        }

        impl<B> Mpu6050<B> {
            /// Creates a driver on a bus adapter, with the ranges at their reset values.
            const fn with_interface(bus: B) -> Self {
                Self {
                    bus,
                    accel_range: AccelFullScale::G2,
                    gyro_range: GyroFullScale::Dps250,
                }
            }
        }

        impl<I> Mpu6050<I2cInterface<I>> {
            /// Creates a driver for the device at `address` on an I²C bus. Does not access the
            /// bus.
            ///
            /// The ranges start at the reset values, ±2 g and ±250 °/s.
            pub const fn new(i2c: I, address: u8) -> Self {
                Self::with_interface(I2cInterface { i2c, address })
            }

            /// Consumes the driver and returns the bus.
            pub fn release(self) -> I {
                self.bus.i2c
            }

            /// Returns the 7-bit device address.
            pub const fn address(&self) -> u8 {
                self.bus.address
            }
        }

        impl<S> Mpu6050<SpiInterface<S>> {
            /// Creates a driver for an MPU-6000 on an SPI bus. Does not access the bus.
            ///
            /// See [`SpiInterface`] for the bus settings. The ranges start at the reset
            /// values, ±2 g and ±250 °/s.
            pub const fn new_spi(spi: S) -> Self {
                Self::with_interface(SpiInterface { spi })
            }

            /// Consumes the driver and returns the bus device.
            pub fn release(self) -> S {
                self.bus.spi
            }
        }

        impl<B: Interface> Mpu6050<B> {
            /// Reads a register.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn read<R: Register>(&mut self) -> Result<R, Error<B::Error>> {
                let mut value = [0];
                self.bus.read_registers(R::ADDRESS, &mut value) $($await)* ?;
                let [value] = value;

                Ok(R::from(value))
            }

            /// Writes a register.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn write<R: WritableRegister>(&mut self, value: R) -> Result<(), Error<B::Error>> {
                self.bus.write_register(R::ADDRESS, value.into()) $($await)* ?;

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
            ) -> Result<(), Error<B::Error>> {
                let value = self.read::<R>() $($await)* ?;

                self.write(change(value)) $($await)*
            }

            /// Checks that the device is an MPU-6050 or MPU-6000. Both report the same
            /// identity.
            ///
            /// # Errors
            ///
            /// Returns [`Error::UnexpectedDevice`] if `WHO_AM_I` holds another value, and
            /// [`Error::Bus`] if the transfer fails.
            pub $($async)? fn verify_identity(&mut self) -> Result<(), Error<B::Error>> {
                match self.read::<WhoAmI>() $($await)* ?.0 {
                    MPU6050_WHO_AM_I => Ok(()),
                    other => Err(Error::UnexpectedDevice(other)),
                }
            }

            /// Resets all registers and waits 100 ms for the reset to complete. The device
            /// then sleeps.
            ///
            /// On SPI, the MPU-6000 register map asks for a second step: the driver also
            /// resets the signal paths, waits another 100 ms, and turns off the I²C interface,
            /// so that I²C traffic cannot switch the device away from SPI.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn reset<D: $delay>(&mut self, delay: &mut D) -> Result<(), Error<B::Error>> {
                // From 0, not from `new()`: the reset value has SLEEP set, and the bring-up writes 0x80.
                self.write(PwrMgmt1::from_bits(0).with_device_reset(true)) $($await)* ?;
                delay.delay_ms(RESET_MS) $($await)*;

                if B::IS_SPI {
                    let all_paths = SignalPathReset::new()
                        .with_gyro_reset(true)
                        .with_accel_reset(true)
                        .with_temp_reset(true);
                    self.write(all_paths) $($await)* ?;
                    delay.delay_ms(RESET_MS) $($await)*;
                    self.write(UserCtrl::new().with_i2c_if_dis(true)) $($await)* ?;
                }

                self.accel_range = AccelFullScale::G2;
                self.gyro_range = GyroFullScale::Dps250;

                Ok(())
            }

            /// Checks the identity, resets the device, wakes it up and applies `config`.
            ///
            /// Takes about 110 ms on I²C and 210 ms on SPI. Samples start at the configured
            /// rate when this returns.
            ///
            /// # Errors
            ///
            /// - [`Error::UnexpectedDevice`] if the device is not an MPU-6050 or MPU-6000.
            ///   Nothing was written then.
            /// - [`Error::Bus`] if a transfer fails.
            pub $($async)? fn init<D: $delay>(
                &mut self,
                config: &Config,
                delay: &mut D,
            ) -> Result<(), Error<B::Error>> {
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
            $($async)? fn apply(&mut self, config: &Config) -> Result<(), Error<B::Error>> {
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
            pub $($async)? fn data_ready(&mut self) -> Result<bool, Error<B::Error>> {
                Ok(self.read::<IntStatus>() $($await)* ?.data_rdy_int())
            }

            /// Reads the accelerometer, temperature and gyroscope registers in one burst.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn read_raw(&mut self) -> Result<RawSample, Error<B::Error>> {
                let mut bytes = [0; RAW_SAMPLE_LEN];
                self.bus.read_registers(AccelXoutH::ADDRESS, &mut bytes) $($await)* ?;

                Ok(RawSample::from_be_bytes(&bytes))
            }

            /// Reads one sample and converts it with the ranges of the last [`init`](Self::init).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn read_sample(&mut self) -> Result<Sample, Error<B::Error>> {
                Ok(self.read_raw() $($await)* ?.scale(self.accel_range, self.gyro_range))
            }
        }
    };
}

pub(crate) use define_driver;
