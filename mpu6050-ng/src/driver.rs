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
        use $crate::calibration::{Gravity, Mean, Offsets};
        use $crate::config::Config;
        use core::num::NonZeroU16;
        use $crate::fifo::{FIFO_SIZE, FifoConfig, MAX_PACKET_LEN};
        use $crate::interface::{I2cInterface, SPI_READ, SpiInterface, sealed::Sealed};
        use $crate::sample::{RAW_SAMPLE_LEN, RawSample, Sample};
        use $crate::self_test::{self, SelfTestReport, Sums, TrimCodes};
        use $crate::{Error, GYRO_START_UP_MS, RESET_MS, WAKE_UP_MS};
        use embedded_hal::i2c::Operation as I2cOperation;
        use embedded_hal::spi::Operation;
        use $crate::dmp::{DMP_CHUNK_LEN, fits, next_chunk};
        use mpu6050_registers::{
            AccelConfig, AccelFullScale, AccelXoutH, BankSel, DlpfConfig, MemRW, PrgmStartH, FifoCountH, FifoEn, FifoRW,
            GyroConfig, GyroFullScale, IntEnable, IntStatus, MPU6050_WHO_AM_I, MotThr, PwrMgmt1,
            PwrMgmt2, Register, WakeFrequency,
            SelfTestX, SignalPathReset, SmplrtDiv, UNFILTERED_GYRO_RATE_HZ, UserCtrl, WhoAmI,
            WritableRegister, XaOffsH, XgOffsUsrH,
        };

        /// Returns `address + len`, for a chunk that [`next_chunk`] planned. Saturates; the
        /// callers check the range with [`fits`] first.
        fn advance(address: u16, len: usize) -> u16 {
            address.saturating_add(u16::try_from(len).unwrap_or(u16::MAX))
        }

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
            /// `start` is a register address, 0x00 to 0x7F. On SPI, bit 7 of the first byte is
            /// the read flag, so the adapter sets it and ignores bit 7 of `start`.
            ///
            /// # Errors
            ///
            /// Returns the bus error if the transfer fails.
            $($async)? fn read_registers(&mut self, start: u8, buffer: &mut [u8]) -> Result<(), Self::Error>;

            /// Writes consecutive registers from `start` on, in one transfer.
            ///
            /// `start` is a register address, 0x00 to 0x7F. On SPI, bit 7 of the first byte is
            /// the read flag, so the adapter clears it and ignores bit 7 of `start`.
            ///
            /// # Errors
            ///
            /// Returns the bus error if the transfer fails.
            $($async)? fn write_registers(&mut self, start: u8, data: &[u8]) -> Result<(), Self::Error>;

            /// Writes one register.
            ///
            /// # Errors
            ///
            /// Returns the bus error if the transfer fails.
            $($async)? fn write_register(&mut self, register: u8, value: u8) -> Result<(), Self::Error> {
                self.write_registers(register, &[value]) $($await)*
            }
        }

        impl<I: $i2c> Interface for I2cInterface<I> {
            type Error = I::Error;

            const IS_SPI: bool = false;

            $($async)? fn read_registers(&mut self, start: u8, buffer: &mut [u8]) -> Result<(), Self::Error> {
                self.i2c.write_read(self.address, &[start], buffer) $($await)*
            }

            $($async)? fn write_registers(&mut self, start: u8, data: &[u8]) -> Result<(), Self::Error> {
                // Adjacent writes go out as one transfer, without a repeated start.
                self.i2c
                    .transaction(self.address, &mut [I2cOperation::Write(&[start]), I2cOperation::Write(data)])
                    $($await)*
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

            $($async)? fn write_registers(&mut self, start: u8, data: &[u8]) -> Result<(), Self::Error> {
                self.spi
                    .transaction(&mut [Operation::Write(&[start & !SPI_READ]), Operation::Write(data)])
                    $($await)*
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
            /// Sample rate of the last [`init`](Self::init) or reset, in Hz.
            sample_rate_hz: u32,
            /// The sources of the FIFO since [`fifo_start`](Self::fifo_start). `None` while
            /// the driver did not start the FIFO.
            fifo: Option<FifoConfig>,
            /// `true` after the FIFO overflowed, until the next [`fifo_start`](Self::fifo_start).
            fifo_overflowed: bool,
        }

        impl<B> Mpu6050<B> {
            /// Creates a driver on a bus adapter, with the ranges at their reset values.
            const fn with_interface(bus: B) -> Self {
                Self {
                    bus,
                    accel_range: AccelFullScale::G2,
                    gyro_range: GyroFullScale::Dps250,
                    sample_rate_hz: UNFILTERED_GYRO_RATE_HZ,
                    fifo: None,
                    fifo_overflowed: false,
                }
            }

            /// Converts a raw sample into physical units with the ranges of the last
            /// [`init`](Self::init), for example a sample from
            /// [`fifo_read`](Self::fifo_read).
            pub fn scale(&self, raw: &RawSample) -> Sample {
                raw.scale(self.accel_range, self.gyro_range)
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
                self.sample_rate_hz = UNFILTERED_GYRO_RATE_HZ;
                self.fifo = None;
                self.fifo_overflowed = false;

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
                self.sample_rate_hz = config.sample_rate_hz();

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

            /// Reads and clears the interrupt status: data ready, FIFO overflow, motion and the
            /// auxiliary I²C master.
            ///
            /// A read clears all flags, so read them together here rather than through
            /// [`data_ready`](Self::data_ready) if more than one interrupt source is on.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn interrupt_status(&mut self) -> Result<IntStatus, Error<B::Error>> {
                self.read::<IntStatus>() $($await)*
            }

            /// Turns on the motion interrupt: motion is detected when an accelerometer axis
            /// exceeds `threshold_mg`. Other interrupt sources stay as they are.
            ///
            /// The threshold has 2 mg steps: it rounds down, and saturates at 510 mg. The
            /// flag shows in [`interrupt_status`](Self::interrupt_status), and with
            /// [`IntPinCfg`](mpu6050_registers::IntPinCfg) on the `INT` pin. With
            /// [`enter_cycle_mode`](Self::enter_cycle_mode), this is a wake-on-motion setup.
            ///
            /// The register map (revision 4.0) documents `MOT_THR` and `MOT_EN` only. The
            /// product specification describes the detection; the driver does not write the
            /// older, undocumented duration and filter registers.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn enable_motion_interrupt(&mut self, threshold_mg: u16) -> Result<(), Error<B::Error>> {
                let steps = u8::try_from(threshold_mg / 2).unwrap_or(u8::MAX);
                self.write(MotThr(steps)) $($await)* ?;

                self.modify(|enable: IntEnable| enable.with_mot_en(true)) $($await)*
            }

            /// Turns off the motion interrupt. Other interrupt sources stay as they are.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn disable_motion_interrupt(&mut self) -> Result<(), Error<B::Error>> {
                self.modify(|enable: IntEnable| enable.with_mot_en(false)) $($await)*
            }

            /// Enters the low-power accelerometer mode: the device sleeps, wakes at `rate`
            /// for one accelerometer sample, and sleeps again. The gyroscopes and the
            /// temperature sensor are off.
            ///
            /// Follows the sequence of the register map for `PWR_MGMT_2`: `CYCLE` on, `SLEEP`
            /// off, `TEMP_DIS` on, then the gyroscopes in standby. Samples keep the
            /// accelerometer range; the gyroscope values are not valid.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn enter_cycle_mode(&mut self, rate: WakeFrequency) -> Result<(), Error<B::Error>> {
                self.modify(|power: PwrMgmt1| power.with_cycle(true).with_sleep(false).with_temp_dis(true))
                    $($await)* ?;
                let standby = PwrMgmt2::new()
                    .with_lp_wake_ctrl(rate)
                    .with_stby_xg(true)
                    .with_stby_yg(true)
                    .with_stby_zg(true);

                self.write(standby) $($await)*
            }

            /// Leaves the low-power accelerometer mode: turns the gyroscopes and the
            /// temperature sensor on again and waits 30 ms, the gyroscope start-up time of
            /// the product specification.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn exit_cycle_mode<D: $delay>(&mut self, delay: &mut D) -> Result<(), Error<B::Error>> {
                self.write(PwrMgmt2::new()) $($await)* ?;
                self.modify(|power: PwrMgmt1| power.with_cycle(false).with_temp_dis(false)) $($await)* ?;
                delay.delay_ms(GYRO_START_UP_MS) $($await)*;

                Ok(())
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
                let raw = self.read_raw() $($await)* ?;

                Ok(self.scale(&raw))
            }

            /// Reads the hardware offset registers.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn read_offsets(&mut self) -> Result<Offsets, Error<B::Error>> {
                let mut accel = [0; 6];
                let mut gyro = [0; 6];
                self.bus.read_registers(XaOffsH::ADDRESS, &mut accel) $($await)* ?;
                self.bus.read_registers(XgOffsUsrH::ADDRESS, &mut gyro) $($await)* ?;

                Ok(Offsets::from_be_bytes(accel, gyro))
            }

            /// Writes the hardware offset registers, for example the result of an earlier
            /// [`calibrate`](Self::calibrate) after [`init`](Self::init).
            ///
            /// Writes `offsets` as they are; to keep the reserved bit 0 of the accelerometer
            /// offsets, write values that [`read_offsets`](Self::read_offsets) or
            /// [`calibrate`](Self::calibrate) returned on this device.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails. The offsets can then be partly
            /// written.
            pub $($async)? fn write_offsets(&mut self, offsets: &Offsets) -> Result<(), Error<B::Error>> {
                let (accel, gyro) = offsets.to_be_bytes();
                for (register, byte) in (XaOffsH::ADDRESS..).zip(accel) {
                    self.bus.write_register(register, byte) $($await)* ?;
                }

                for (register, byte) in (XgOffsUsrH::ADDRESS..).zip(gyro) {
                    self.bus.write_register(register, byte) $($await)* ?;
                }

                Ok(())
            }

            /// Calibrates the offsets: averages `samples` samples at rest, corrects the
            /// offset registers so that the averages become the values of `gravity`, and
            /// returns the new offsets.
            ///
            /// Call it after [`init`](Self::init), with the device at rest and the axis of
            /// `gravity` vertical. Reads one sample per sample period, so 500 samples at the
            /// default 100 Hz take 5 s. A second call refines the result. The offsets are lost
            /// at the next reset: store them and write them with
            /// [`write_offsets`](Self::write_offsets).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails. The offsets can then be partly
            /// written.
            pub $($async)? fn calibrate<D: $delay>(
                &mut self,
                gravity: Gravity,
                samples: NonZeroU16,
                delay: &mut D,
            ) -> Result<Offsets, Error<B::Error>> {
                let period_us = 1_000_000_u32.checked_div(self.sample_rate_hz).unwrap_or(1_000);
                let mut mean = Mean::default();
                for _ in 0..samples.get() {
                    delay.delay_us(period_us) $($await)*;
                    let sample = self.read_sample() $($await)* ?;
                    mean.add(&sample);
                }

                let (accel_error, gyro_error) = mean.errors(samples.get(), gravity);
                let offsets = self.read_offsets() $($await)* ?.corrected(accel_error, gyro_error);
                self.write_offsets(&offsets) $($await)* ?;

                Ok(offsets)
            }

            /// Runs the self-test of all axes and compares the responses with the factory
            /// trim. Call it after [`init`](Self::init), with the device at rest.
            ///
            /// Sets ±250 °/s, ±8 g and a 1 kHz sample rate, averages 10 samples with
            /// self-test off and 10 with self-test on, and restores the filter, rate and range
            /// registers. Takes about 140 ms. [`SelfTestReport::passed`] gives the verdict.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails. The device can then still be in
            /// self-test: call [`init`](Self::init).
            pub $($async)? fn self_test<D: $delay>(&mut self, delay: &mut D) -> Result<SelfTestReport, Error<B::Error>> {
                let filter = self.read::<mpu6050_registers::Config>() $($await)* ?;
                let divider = self.read::<SmplrtDiv>() $($await)* ?;
                let gyro = self.read::<GyroConfig>() $($await)* ?;
                let accel = self.read::<AccelConfig>() $($await)* ?;

                self.write(mpu6050_registers::Config::new().with_dlpf_cfg(DlpfConfig::Hz44)) $($await)* ?;
                self.write(SmplrtDiv(0)) $($await)* ?;
                let off = self.self_test_measure(false, delay) $($await)* ?;
                let on = self.self_test_measure(true, delay) $($await)* ?;

                let mut codes = [0; 4];
                self.bus.read_registers(SelfTestX::ADDRESS, &mut codes) $($await)* ?;

                self.write(filter) $($await)* ?;
                self.write(divider) $($await)* ?;
                self.write(gyro) $($await)* ?;
                self.write(accel) $($await)* ?;

                let (gyro_response, accel_response) = on.response_over(off);

                Ok(TrimCodes::from_registers(codes).report(gyro_response, accel_response))
            }

            /// Sets the self-test ranges with self-test on or off, waits for the outputs to
            /// settle, and sums [`self_test::SAMPLES`] samples.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            $($async)? fn self_test_measure<D: $delay>(&mut self, enabled: bool, delay: &mut D) -> Result<Sums, Error<B::Error>> {
                let gyro = GyroConfig::new()
                    .with_fs_sel(GyroFullScale::Dps250)
                    .with_xg_st(enabled)
                    .with_yg_st(enabled)
                    .with_zg_st(enabled);
                let accel = AccelConfig::new()
                    .with_afs_sel(AccelFullScale::G8)
                    .with_xa_st(enabled)
                    .with_ya_st(enabled)
                    .with_za_st(enabled);
                self.write(gyro) $($await)* ?;
                self.write(accel) $($await)* ?;
                delay.delay_ms(self_test::SETTLE_MS) $($await)*;

                let mut sums = Sums::default();
                for _ in 0..self_test::SAMPLES {
                    let raw = self.read_raw() $($await)* ?;
                    sums.add(&raw);
                    delay.delay_ms(self_test::SAMPLE_INTERVAL_MS) $($await)*;
                }

                Ok(sums)
            }

            /// Empties the FIFO and starts to collect the sources of `config`, one packet per
            /// sample.
            ///
            /// Stops the FIFO, resets it while it is stopped (the device ignores a reset of a
            /// running FIFO), selects the sources, and starts it again. This also clears a
            /// [`Error::FifoOverflow`].
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn fifo_start(&mut self, config: FifoConfig) -> Result<(), Error<B::Error>> {
                self.modify(|user: UserCtrl| user.with_fifo_en(false)) $($await)* ?;
                self.write(FifoEn::new()) $($await)* ?;
                self.modify(|user: UserCtrl| user.with_fifo_reset(true)) $($await)* ?;
                self.write(config.fifo_en()) $($await)* ?;
                self.modify(|user: UserCtrl| user.with_fifo_en(true)) $($await)* ?;

                self.fifo = Some(config);
                self.fifo_overflowed = false;

                Ok(())
            }

            /// Stops the FIFO. Its content stays until the next [`fifo_start`](Self::fifo_start).
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if a transfer fails.
            pub $($async)? fn fifo_stop(&mut self) -> Result<(), Error<B::Error>> {
                self.write(FifoEn::new()) $($await)* ?;
                self.modify(|user: UserCtrl| user.with_fifo_en(false)) $($await)* ?;
                self.fifo = None;

                Ok(())
            }

            /// Returns the number of bytes in the FIFO.
            ///
            /// Reads `FIFO_COUNT_H` and `FIFO_COUNT_L` in one burst: the high byte latches the
            /// count, so a read of the low byte alone returns an old value.
            ///
            /// # Errors
            ///
            /// Returns [`Error::Bus`] if the transfer fails.
            pub $($async)? fn fifo_len(&mut self) -> Result<u16, Error<B::Error>> {
                let mut count = [0; 2];
                self.bus.read_registers(FifoCountH::ADDRESS, &mut count) $($await)* ?;

                Ok(u16::from_be_bytes(count))
            }

            /// Reads raw bytes from the FIFO into `buffer`, in one burst, and returns how many it
            /// read: the FIFO length, at most `buffer.len()`.
            ///
            /// For FIFO data that [`fifo_read`](Self::fifo_read) does not decode, such as DMP
            /// packets or the data of the auxiliary I²C master. The caller finds the packet
            /// boundaries.
            ///
            /// # Errors
            ///
            /// - [`Error::FifoOverflow`] if the FIFO is full: bytes are lost, so the data no
            ///   longer starts at a packet boundary. As with [`fifo_read`](Self::fifo_read),
            ///   the error repeats until [`fifo_start`](Self::fifo_start), even if a read
            ///   drained the FIFO in between. For DMP packets, restart with
            ///   [`FifoConfig::default`]: no sensor sources, only the DMP writes to the FIFO.
            /// - [`Error::Bus`] if a transfer fails. The bytes read are then lost.
            pub $($async)? fn fifo_read_bytes(&mut self, buffer: &mut [u8]) -> Result<usize, Error<B::Error>> {
                if self.fifo_overflowed {
                    return Err(Error::FifoOverflow);
                }

                let count = self.fifo_len() $($await)* ?;
                if count >= FIFO_SIZE {
                    self.fifo_overflowed = true;
                    return Err(Error::FifoOverflow);
                }

                let len = buffer.len().min(usize::from(count));
                let Some(bytes) = buffer.get_mut(..len) else {
                    return Ok(0);
                };

                if !bytes.is_empty() {
                    self.bus.read_registers(FifoRW::ADDRESS, bytes) $($await)* ?;
                }

                Ok(len)
            }

            /// Writes `data` to the DMP memory from `address` on.
            ///
            /// See [`dmp`](crate::dmp) for the addresses. The device must be awake.
            ///
            /// # Errors
            ///
            /// - [`Error::DmpAddress`] if the data would reach past
            ///   [`DMP_MAX_ADDRESS`](crate::dmp::DMP_MAX_ADDRESS). Nothing is written then.
            /// - [`Error::Bus`] if a transfer fails. The data can then be partly written.
            pub $($async)? fn write_dmp_memory(&mut self, address: u16, data: &[u8]) -> Result<(), Error<B::Error>> {
                if !fits(address, data.len()) {
                    return Err(Error::DmpAddress);
                }

                let mut address = address;
                let mut rest = data;
                while let Some(chunk) = next_chunk(address, rest.len()) {
                    let (bytes, tail) = rest.split_at_checked(chunk.len).ok_or(Error::DmpAddress)?;
                    self.bus.write_registers(BankSel::ADDRESS, &chunk.select) $($await)* ?;
                    self.bus.write_registers(MemRW::ADDRESS, bytes) $($await)* ?;
                    address = advance(address, chunk.len);
                    rest = tail;
                }

                Ok(())
            }

            /// Reads the DMP memory from `address` on into `buffer`.
            ///
            /// See [`dmp`](crate::dmp) for the addresses. The device must be awake.
            ///
            /// # Errors
            ///
            /// - [`Error::DmpAddress`] if the buffer would reach past
            ///   [`DMP_MAX_ADDRESS`](crate::dmp::DMP_MAX_ADDRESS). Nothing is read then.
            /// - [`Error::Bus`] if a transfer fails.
            pub $($async)? fn read_dmp_memory(&mut self, address: u16, buffer: &mut [u8]) -> Result<(), Error<B::Error>> {
                if !fits(address, buffer.len()) {
                    return Err(Error::DmpAddress);
                }

                let mut address = address;
                let mut rest = buffer;
                while let Some(chunk) = next_chunk(address, rest.len()) {
                    let (bytes, tail) = rest.split_at_mut_checked(chunk.len).ok_or(Error::DmpAddress)?;
                    self.bus.write_registers(BankSel::ADDRESS, &chunk.select) $($await)* ?;
                    self.bus.read_registers(MemRW::ADDRESS, bytes) $($await)* ?;
                    address = advance(address, chunk.len);
                    rest = tail;
                }

                Ok(())
            }

            /// Loads a DMP program: writes `image` to the DMP memory from address 0 on, reads
            /// each chunk back, and sets the program start address to `start`.
            ///
            /// The device must be awake, for example after [`init`](Self::init). The memory is
            /// volatile: load the program after every power-up. The driver ships no program;
            /// see [`dmp`](crate::dmp). To run it afterwards, set `USER_CTRL.DMP_EN`, for
            /// example with [`modify`](Self::modify).
            ///
            /// # Errors
            ///
            /// - [`Error::DmpAddress`] if the image is larger than the DMP memory.
            /// - [`Error::DmpVerify`] with the first address of a chunk that reads back
            ///   different. The start address is not set then.
            /// - [`Error::Bus`] if a transfer fails.
            pub $($async)? fn load_dmp_program(&mut self, image: &[u8], start: u16) -> Result<(), Error<B::Error>> {
                if !fits(0, image.len()) {
                    return Err(Error::DmpAddress);
                }

                let mut address = 0_u16;
                for chunk in image.chunks(DMP_CHUNK_LEN) {
                    self.write_dmp_memory(address, chunk) $($await)* ?;
                    let mut readback = [0; DMP_CHUNK_LEN];
                    let readback = readback.get_mut(..chunk.len()).ok_or(Error::DmpAddress)?;
                    self.read_dmp_memory(address, readback) $($await)* ?;
                    if readback != chunk {
                        return Err(Error::DmpVerify(address));
                    }

                    address = advance(address, chunk.len());
                }

                self.bus.write_registers(PrgmStartH::ADDRESS, &start.to_be_bytes()) $($await)* ?;

                Ok(())
            }

            /// Reads whole packets from the FIFO into `samples` and returns how many it read.
            ///
            /// Reads at most `samples.len()` packets, and no partial packet. Sources that the
            /// [`FifoConfig`] leaves out read 0; [`scale`](Self::scale) converts the samples.
            /// Returns 0 if the driver did not start the FIFO.
            ///
            /// # Errors
            ///
            /// - [`Error::FifoOverflow`] if the FIFO is full. Samples are lost then, and the
            ///   packet boundaries are unknown. The error repeats until
            ///   [`fifo_start`](Self::fifo_start). A FIFO that is exactly full, without loss,
            ///   gives the same error: the device cannot tell the two cases apart.
            /// - [`Error::Bus`] if a transfer fails. The packets that were read before the
            ///   failure are lost.
            pub $($async)? fn fifo_read(&mut self, samples: &mut [RawSample]) -> Result<usize, Error<B::Error>> {
                let Some(config) = self.fifo else {
                    return Ok(0);
                };

                if self.fifo_overflowed {
                    return Err(Error::FifoOverflow);
                }

                let count = self.fifo_len() $($await)* ?;
                if count >= FIFO_SIZE {
                    self.fifo_overflowed = true;
                    return Err(Error::FifoOverflow);
                }

                let available = usize::from(count).checked_div(config.packet_len()).unwrap_or(0);
                let packets = available.min(samples.len());
                let mut buffer = [0; MAX_PACKET_LEN];
                let packet = buffer.get_mut(..config.packet_len()).unwrap_or_default();

                for sample in samples.iter_mut().take(packets) {
                    self.bus.read_registers(FifoRW::ADDRESS, packet) $($await)* ?;
                    *sample = RawSample::from_fifo_packet(config, packet);
                }

                Ok(packets)
            }
        }
    };
}

pub(crate) use define_driver;
