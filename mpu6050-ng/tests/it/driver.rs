//! Driver tests against the behavioral model.
//!
//! Every test in [`driver_tests!`] runs against the blocking driver and, with the `async`
//! feature, against the async driver. Test bodies call the driver through `aw!(…)`, which
//! awaits the call in the async variant.

use core::cell::RefCell;
use core::num::NonZeroU16;
use embedded_hal::i2c::{ErrorKind, NoAcknowledgeSource};
use mpu6050_ng::registers::{AccelFullScale, IntPinCfg, WakeFrequency};
use mpu6050_ng::{Config, Error, FifoConfig, Gravity, RawSample, SELF_TEST_TOLERANCE_PERCENT};
use mpu6050_sim::{FakeDelay, FakeI2c, FakeSpi, Mpu6050Model};

/// Device address that the tests use: `AD0` low.
const ADDRESS: u8 = 0x68;

/// `PWR_MGMT_1`, the register that resets and wakes the device.
const PWR_MGMT_1: u8 = 0x6B;

/// The reset time that `init` must wait, in nanoseconds of model time: 100 ms.
const RESET_NS: u64 = 100_000_000;

/// The clock settling time that `init` must wait, in nanoseconds of model time: 10 ms.
const WAKE_UP_NS: u64 = 10_000_000;

/// Returns a model that is awake, so that it accepts samples without a bring-up.
fn awake_model() -> RefCell<Mpu6050Model> {
    let mut model = Mpu6050Model::new();
    model.set_register(PWR_MGMT_1, 0);

    RefCell::new(model)
}

/// Returns an initialized model whose factory trim codes are 1 on every axis: a gyroscope
/// trim of 3275 LSB (−3275 on Y) and an accelerometer trim of 1392.64 LSB.
fn trimmed_model() -> RefCell<Mpu6050Model> {
    let model = awake_model();
    {
        let mut model = model.borrow_mut();
        for register in [0x0D, 0x0E, 0x0F] {
            model.set_register(register, 0x01);
        }

        model.set_register(0x10, 0b00_01_01_01);
        model.set_sample([100, -200, 16_000], 0, [-30, 20, 10]);
    }

    model
}

/// Defines each test once per driver API.
macro_rules! driver_tests {
    ($($(#[doc = $doc:literal])* $name:ident $body:block)*) => {
        /// The tests against the blocking driver.
        mod blocking {
            use super::*;
            use mpu6050_ng::Mpu6050 as Driver;

            /// Calls the driver as is.
            macro_rules! aw {
                ($call:expr) => {
                    $call
                };
            }

            $(
                $(#[doc = $doc])*
                #[test]
                fn $name() $body
            )*
        }

        /// The tests against the async driver.
        #[cfg(feature = "async")]
        mod asynchronous {
            use super::*;
            use mpu6050_ng::asynch::Mpu6050 as Driver;

            /// Awaits the driver call.
            macro_rules! aw {
                ($call:expr) => {
                    $call.await
                };
            }

            $(
                $(#[doc = $doc])*
                #[test]
                fn $name() {
                    embassy_futures::block_on(async $body)
                }
            )*
        }
    };
}

driver_tests! {
    /// Checks that `init` writes the bring-up sequence in order, with the reset and wake-up
    /// delays in between.
    init_writes_the_bring_up_sequence {
        let model = RefCell::new(Mpu6050Model::new());
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        aw!(imu.init(&Config::default(), &mut FakeDelay::new(&model))).unwrap();

        let model = model.borrow();
        let writes: Vec<_> = model.writes().iter().map(|w| (w.register, w.value)).collect();
        assert_eq!(
            writes,
            [
                (0x6B, 0x80),
                (0x6B, 0x01),
                (0x1A, 0x03),
                (0x19, 9),
                (0x1B, 0x00),
                (0x1C, 0x00),
                (0x37, 0x10),
                (0x38, 0x01),
            ]
        );

        let at = |index: usize| model.writes()[index].at_ns;
        assert!(at(1).abs_diff(at(0)) >= RESET_NS, "waits for the reset");
        assert!(at(2).abs_diff(at(1)) >= WAKE_UP_NS, "waits for the clock");
        assert!(!model.is_sleeping());
    }

    /// Checks that `init` stops before any write if the identity is wrong.
    init_rejects_another_device {
        let model = RefCell::new(Mpu6050Model::new());
        model.borrow_mut().set_register(0x75, 0x70);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        let result = aw!(imu.init(&Config::default(), &mut FakeDelay::new(&model)));

        assert_eq!(result, Err(Error::UnexpectedDevice(0x70)));
        assert_eq!(model.borrow().writes(), []);
    }

    /// Checks that a missing device is a bus error, not a panic or a wrong identity.
    missing_device_is_a_bus_error {
        let model = RefCell::new(Mpu6050Model::new());
        let mut imu = Driver::new(FakeI2c::new(&model), 0x69);

        let result = aw!(imu.verify_identity());

        assert_eq!(
            result,
            Err(Error::Bus(ErrorKind::NoAcknowledge(NoAcknowledgeSource::Address)))
        );
    }

    /// Checks that a device that drops off the bus at any point of the bring-up gives a bus
    /// error, and that the driver writes nothing after the failed transfer.
    init_stops_at_the_first_nack {
        // The bring-up has 9 transfers: one write-read (2 starts) and 8 writes.
        for good_starts in 0..10 {
            let model = RefCell::new(Mpu6050Model::new());
            model.borrow_mut().nack_after(good_starts);
            let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

            let result = aw!(imu.init(&Config::default(), &mut FakeDelay::new(&model)));

            assert_eq!(
                result,
                Err(Error::Bus(ErrorKind::NoAcknowledge(NoAcknowledgeSource::Address))),
                "NACK after {good_starts} starts"
            );
            let completed_writes = usize::try_from(good_starts.saturating_sub(2)).unwrap();
            assert_eq!(model.borrow().writes().len(), completed_writes);
        }
    }

    /// Checks that a corrupted identity byte stops the bring-up before any write.
    corrupted_identity_is_rejected {
        let model = RefCell::new(Mpu6050Model::new());
        model.borrow_mut().corrupt_read(0, 0x01);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        let result = aw!(imu.init(&Config::default(), &mut FakeDelay::new(&model)));

        assert_eq!(result, Err(Error::UnexpectedDevice(0x69)));
        assert_eq!(model.borrow().writes(), []);
    }

    /// Checks the SPI bring-up of the MPU-6000: the signal path reset after the device
    /// reset, both with their delay, then I²C turned off before the configuration.
    spi_init_resets_the_signal_paths_and_turns_off_i2c {
        let model = RefCell::new(Mpu6050Model::new());
        let mut imu = Driver::new_spi(FakeSpi::new(&model));

        aw!(imu.init(&Config::default(), &mut FakeDelay::new(&model))).unwrap();

        let writes: Vec<_> = model.borrow().writes().iter().map(|w| (w.register, w.value)).collect();
        assert_eq!(
            writes[..4],
            [(0x6B, 0x80), (0x68, 0x07), (0x6A, 0x10), (0x6B, 0x01)]
        );
        let at = |index: usize| model.borrow().writes()[index].at_ns;
        assert!(at(1).abs_diff(at(0)) >= RESET_NS, "waits for the device reset");
        assert!(at(2).abs_diff(at(1)) >= RESET_NS, "waits for the signal path reset");

        let mut over_i2c = Driver::new(FakeI2c::new(&model), ADDRESS);
        assert!(aw!(over_i2c.verify_identity()).is_err(), "I²C is off");
    }

    /// Checks a burst read over SPI.
    spi_reads_samples {
        let model = awake_model();
        model.borrow_mut().set_sample([1, -2, 3], 4, [-5, 6, -7]);
        let mut imu = Driver::new_spi(FakeSpi::new(&model));

        let raw = aw!(imu.read_raw()).unwrap();

        assert_eq!((raw.accel, raw.temperature, raw.gyro), ([1, -2, 3], 4, [-5, 6, -7]));
    }

    /// Checks the decoding and scaling of a burst read.
    read_sample_decodes_big_endian_values {
        let model = awake_model();
        model.borrow_mut().set_sample([16_384, -16_384, 0], 0, [131, -131, 1_310]);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        let raw = aw!(imu.read_raw()).unwrap();
        let sample = aw!(imu.read_sample()).unwrap();

        assert_eq!(raw.accel, [16_384, -16_384, 0]);
        assert_eq!(raw.gyro, [131, -131, 1_310]);
        assert_eq!(sample.accel_g, [1.0, -1.0, 0.0]);
        assert_eq!(sample.gyro_dps, [1.0, -1.0, 10.0]);
        assert!((sample.temperature_celsius - 36.53).abs() < 1e-4);
    }

    /// Checks that samples scale with the configured range, and with the reset range after
    /// a reset.
    samples_follow_the_configured_range {
        let model = RefCell::new(Mpu6050Model::new());
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        let config = Config { accel_range: AccelFullScale::G16, ..Config::default() };

        aw!(imu.init(&config, &mut FakeDelay::new(&model))).unwrap();
        model.borrow_mut().set_sample([2_048, 0, 0], 0, [0; 3]);
        assert_eq!(aw!(imu.read_sample()).unwrap().accel_g[0], 1.0);

        aw!(imu.reset(&mut FakeDelay::new(&model))).unwrap();
        // The reset clears the data registers and sends the device to sleep.
        model.borrow_mut().set_register(PWR_MGMT_1, 0);
        model.borrow_mut().set_sample([2_048, 0, 0], 0, [0; 3]);

        assert_eq!(aw!(imu.read_sample()).unwrap().accel_g[0], 0.125);
    }

    /// Checks that reading the data-ready flag clears it.
    data_ready_clears_on_read {
        let model = awake_model();
        model.borrow_mut().set_sample([0; 3], 0, [0; 3]);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        assert!(aw!(imu.data_ready()).unwrap());
        assert!(!aw!(imu.data_ready()).unwrap());
    }

    /// Checks that the FIFO returns one packet per sample, in register order, and that the
    /// sources it leaves out read 0.
    fifo_collects_packets_in_register_order {
        let model = awake_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        aw!(imu.fifo_start(FifoConfig::ACCEL_GYRO)).unwrap();
        for step in 1..=3_i16 {
            model.borrow_mut().set_sample([step, step.wrapping_neg(), 100], 999, [7, 8, step.wrapping_neg()]);
        }

        let mut samples = [RawSample::default(); 4];
        let read = aw!(imu.fifo_read(&mut samples)).unwrap();

        assert_eq!(read, 3);
        assert_eq!(samples[1].accel, [2, -2, 100]);
        assert_eq!(samples[1].temperature, 0, "not collected");
        assert_eq!(samples[2].gyro, [7, 8, -3]);
        assert_eq!(model.borrow().fifo_len(), 0);
    }

    /// Checks that `fifo_start` empties a FIFO that already runs: the device ignores a reset
    /// while the FIFO is enabled, so the driver must stop it first.
    fifo_start_discards_old_data {
        let model = awake_model();
        model.borrow_mut().set_register(0x23, 0xF8);
        model.borrow_mut().set_register(0x6A, 0x40);
        model.borrow_mut().set_sample([1; 3], 1, [1; 3]);
        assert_eq!(model.borrow().fifo_len(), 14);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        aw!(imu.fifo_start(FifoConfig::ALL)).unwrap();

        assert_eq!(aw!(imu.fifo_len()).unwrap(), 0);
    }

    /// Checks that an overflow is an error until the next start, because the packet
    /// boundaries are lost.
    fifo_overflow_is_an_error_until_restart {
        let model = awake_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        aw!(imu.fifo_start(FifoConfig::ALL)).unwrap();
        for _ in 0_u8..80 {
            model.borrow_mut().set_sample([1; 3], 1, [1; 3]);
        }

        let mut samples = [RawSample::default(); 8];
        assert_eq!(aw!(imu.fifo_read(&mut samples)), Err(Error::FifoOverflow));
        assert_eq!(aw!(imu.fifo_read(&mut samples)), Err(Error::FifoOverflow));

        aw!(imu.fifo_start(FifoConfig::ALL)).unwrap();
        assert_eq!(aw!(imu.fifo_read(&mut samples)), Ok(0));
    }

    /// Checks that a read stops at the end of the buffer and leaves the rest in the FIFO.
    fifo_read_stops_at_the_end_of_the_buffer {
        let model = awake_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        aw!(imu.fifo_start(FifoConfig::ALL)).unwrap();
        for _ in 0_u8..5 {
            model.borrow_mut().set_sample([1; 3], 1, [1; 3]);
        }

        let mut samples = [RawSample::default(); 2];

        assert_eq!(aw!(imu.fifo_read(&mut samples)), Ok(2));
        assert_eq!(aw!(imu.fifo_len()), Ok(3 * 14));
    }

    /// Checks the two-byte count and that a driver without a started FIFO reads nothing.
    fifo_len_counts_bytes {
        let model = awake_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        let mut samples = [RawSample::default(); 1];
        assert_eq!(aw!(imu.fifo_read(&mut samples)), Ok(0), "not started");

        aw!(imu.fifo_start(FifoConfig::ACCEL_GYRO)).unwrap();
        for _ in 0_u8..25 {
            model.borrow_mut().set_sample([1; 3], 1, [1; 3]);
        }

        assert_eq!(aw!(imu.fifo_len()), Ok(300));
    }

    /// Checks that a device that responds with its factory trim passes, that the self-test
    /// ran with the self-test bits on at ±250 °/s and ±8 g, and that it restored the
    /// configuration.
    self_test_passes_with_the_factory_response {
        let model = trimmed_model();
        model.borrow_mut().set_self_test_response([1_393; 3], [3_275, -3_275, 3_275]);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        let mut delay = FakeDelay::new(&model);
        aw!(imu.init(&Config::default(), &mut delay)).unwrap();
        let before: Vec<u8> = [0x19, 0x1A, 0x1B, 0x1C].map(|r| model.borrow().register(r)).to_vec();

        let report = aw!(imu.self_test(&mut delay)).unwrap();

        assert!(report.passed(SELF_TEST_TOLERANCE_PERCENT), "{report:?}");
        assert!(report.accel_change_percent.iter().all(|c| c.unwrap().abs() < 0.1));
        let after: Vec<u8> = [0x19, 0x1A, 0x1B, 0x1C].map(|r| model.borrow().register(r)).to_vec();
        assert_eq!(after, before, "restores rate, filter and ranges");
        let writes: Vec<_> = model.borrow().writes().iter().map(|w| (w.register, w.value)).collect();
        assert!(writes.contains(&(0x1B, 0xE0)), "gyro self-test at ±250 °/s");
        assert!(writes.contains(&(0x1C, 0xF0)), "accel self-test at ±8 g");
    }

    /// Checks that a device without a self-test response fails.
    self_test_fails_without_a_response {
        let model = trimmed_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        let report = aw!(imu.self_test(&mut FakeDelay::new(&model))).unwrap();

        assert!(!report.passed(SELF_TEST_TOLERANCE_PERCENT));
        assert_eq!(report.gyro_change_percent, [Some(-100.0); 3]);
    }

    /// Checks that a calibration moves the outputs to 0 °/s and to 1 g on the vertical axis,
    /// that it keeps bit 0 of the factory accelerometer offsets, and that the offsets survive
    /// a new `init` only through `write_offsets`.
    calibrate_zeroes_the_errors {
        let model = RefCell::new(Mpu6050Model::new());
        model.borrow_mut().set_factory_accel_offsets([101, -40, 1001]);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        let mut delay = FakeDelay::new(&model);
        aw!(imu.init(&Config::default(), &mut delay)).unwrap();
        // The sensor errors, in LSB at ±2 g and ±250 °/s, before the offsets.
        model.borrow_mut().set_sample([-500, 300, 7_384], 0, [40, -80, 12]);
        let factory = aw!(imu.read_offsets()).unwrap();

        let samples = NonZeroU16::new(8).unwrap();
        let offsets = aw!(imu.calibrate(Gravity::ZUp, samples, &mut delay)).unwrap();

        let sample = aw!(imu.read_sample()).unwrap();
        for (value, expected) in sample.accel_g.into_iter().zip([0.0, 0.0, 1.0]) {
            assert!((value - expected).abs() < 0.002, "accel {:?}", sample.accel_g);
        }

        assert!(sample.gyro_dps.iter().all(|value| value.abs() < 0.05), "{:?}", sample.gyro_dps);
        let bit_zero = |accel: [i16; 3]| accel.map(|offset| offset & 1);
        assert_eq!(bit_zero(offsets.accel), bit_zero(factory.accel));

        aw!(imu.init(&Config::default(), &mut delay)).unwrap();
        assert_eq!(aw!(imu.read_offsets()), Ok(factory), "reset restores the factory offsets");
        aw!(imu.write_offsets(&offsets)).unwrap();
        assert_eq!(aw!(imu.read_offsets()), Ok(offsets));
    }

    /// Checks that the interrupt status returns all flags and clears them.
    interrupt_status_returns_all_flags {
        let model = awake_model();
        model.borrow_mut().set_register(0x3A, 0x51);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        let status = aw!(imu.interrupt_status()).unwrap();

        assert!(status.data_rdy_int() && status.fifo_oflow_int() && status.mot_int());
        assert_eq!(u8::from(aw!(imu.interrupt_status()).unwrap()), 0);
    }

    /// Checks the motion threshold in 2 mg steps with saturation, and that the motion
    /// interrupt leaves the other interrupt sources on.
    motion_interrupt_keeps_other_sources {
        let model = RefCell::new(Mpu6050Model::new());
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        let mut delay = FakeDelay::new(&model);
        aw!(imu.init(&Config::default(), &mut delay)).unwrap();

        aw!(imu.enable_motion_interrupt(101)).unwrap();
        assert_eq!(model.borrow().register(0x1F), 50);
        assert_eq!(model.borrow().register(0x38), 0x41, "data ready stays on");

        aw!(imu.enable_motion_interrupt(1_000)).unwrap();
        assert_eq!(model.borrow().register(0x1F), 255);

        aw!(imu.disable_motion_interrupt()).unwrap();
        assert_eq!(model.borrow().register(0x38), 0x01);
    }

    /// Checks the cycle mode sequence of the register map, and the gyroscope start-up time
    /// on exit.
    cycle_mode_follows_the_register_map {
        let model = RefCell::new(Mpu6050Model::new());
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        let mut delay = FakeDelay::new(&model);
        aw!(imu.init(&Config::default(), &mut delay)).unwrap();
        let before = model.borrow().writes().len();

        aw!(imu.enter_cycle_mode(WakeFrequency::Hz20)).unwrap();
        assert_eq!(model.borrow().register(0x6B), 0x29, "CYCLE, TEMP_DIS, PLL X");
        assert_eq!(model.borrow().register(0x6C), 0x87, "20 Hz, gyroscopes in standby");
        let order: Vec<u8> = model.borrow().writes()[before..].iter().map(|w| w.register).collect();
        assert_eq!(order, [0x6B, 0x6C]);

        aw!(imu.exit_cycle_mode(&mut delay)).unwrap();
        let returned_at = model.borrow().now_ns();
        let last_write_at = model.borrow().writes().last().unwrap().at_ns;
        assert_eq!(model.borrow().register(0x6B), 0x01);
        assert_eq!(model.borrow().register(0x6C), 0x00);
        assert!(returned_at.abs_diff(last_write_at) >= 30_000_000, "waits for the gyroscopes");
    }

    /// Checks that a DMP program lands in the memory across banks, reads back, and sets the
    /// start address, on I²C and on SPI.
    dmp_program_loads_on_both_buses {
        let image: Vec<u8> = (0..=u8::MAX).cycle().skip(7).take(700).collect();
        for spi in [false, true] {
            let model = awake_model();
            if spi {
                aw!(Driver::new_spi(FakeSpi::new(&model)).load_dmp_program(&image, 0x0400)).unwrap();
            } else {
                aw!(Driver::new(FakeI2c::new(&model), ADDRESS).load_dmp_program(&image, 0x0400)).unwrap();
            }

            let model = model.borrow();
            assert_eq!(model.dmp_memory().get(..700), Some(&image[..]), "spi: {spi}");
            assert_eq!(model.dmp_program_start(), 0x0400);
        }
    }

    /// Checks that memory reads and writes split at the bank end and round-trip.
    dmp_memory_round_trips_across_a_bank {
        let model = awake_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        let data: Vec<u8> = (1..=20).collect();

        aw!(imu.write_dmp_memory(0x00F8, &data)).unwrap();
        let mut read = [0; 20];
        aw!(imu.read_dmp_memory(0x00F8, &mut read)).unwrap();

        assert_eq!(read[..], data[..]);
        assert_eq!(model.borrow().dmp_memory().get(0x100), Some(&9), "bank 1 starts at byte 9");
    }

    /// Checks that a transfer past the last bank fails before any write.
    dmp_memory_ends_at_bank_31 {
        let model = awake_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        assert_eq!(aw!(imu.write_dmp_memory(0x1FF8, &[0; 9])), Err(Error::DmpAddress));
        assert_eq!(aw!(imu.load_dmp_program(&[0; 0x2001], 0)), Err(Error::DmpAddress));
        assert_eq!(model.borrow().writes(), []);
        aw!(imu.write_dmp_memory(0x1FF8, &[0; 8])).unwrap();
    }

    /// Checks that a corrupted read-back stops the load before the start address.
    dmp_load_detects_a_bad_read_back {
        let model = awake_model();
        model.borrow_mut().corrupt_read(0, 0x01);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        let result = aw!(imu.load_dmp_program(&[0x55; 40], 0x0400));

        assert_eq!(result, Err(Error::DmpVerify(0)));
        assert_eq!(model.borrow().dmp_program_start(), 0);
    }

    /// Checks that raw FIFO reads return the bytes in order, at most the buffer, and report
    /// an overflow until the next `fifo_start`.
    fifo_read_bytes_returns_raw_bytes {
        let model = awake_model();
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);
        aw!(imu.fifo_start(FifoConfig { accel: true, temperature: false, gyro: false })).unwrap();
        model.borrow_mut().set_sample([0x0102, 0x0304, 0x0506], 0, [0; 3]);

        let mut bytes = [0; 4];
        assert_eq!(aw!(imu.fifo_read_bytes(&mut bytes)), Ok(4));
        assert_eq!(bytes, [1, 2, 3, 4]);
        let mut rest = [0; 8];
        assert_eq!(aw!(imu.fifo_read_bytes(&mut rest)), Ok(2));
        assert_eq!(rest[..2], [5, 6]);

        for _ in 0_u8..200 {
            model.borrow_mut().set_sample([1; 3], 0, [0; 3]);
        }

        assert_eq!(aw!(imu.fifo_read_bytes(&mut rest)), Err(Error::FifoOverflow));
        let mut drain = [0; 1024];
        assert_eq!(aw!(imu.fifo_read_bytes(&mut drain)), Err(Error::FifoOverflow), "latched");

        aw!(imu.fifo_start(FifoConfig::default())).unwrap();
        assert_eq!(aw!(imu.fifo_read_bytes(&mut rest)), Ok(0), "restarted, empty");
    }

    /// Checks register access by type.
    modify_changes_one_field {
        let model = RefCell::new(Mpu6050Model::new());
        model.borrow_mut().set_register(0x37, 0x10);
        let mut imu = Driver::new(FakeI2c::new(&model), ADDRESS);

        aw!(imu.modify(|pin: IntPinCfg| pin.with_i2c_bypass_en(true))).unwrap();

        assert_eq!(model.borrow().register(0x37), 0x12);
    }
}

/// Checks that the driver runs on a shared bus from `embedded-hal-bus`, next to another
/// device on the same bus.
#[test]
fn shares_the_bus_through_embedded_hal_bus() {
    use embedded_hal::i2c::I2c;
    use embedded_hal_bus::i2c::RefCellDevice;

    let model = awake_model();
    let bus = RefCell::new(FakeI2c::new(&model));
    let mut imu = mpu6050_ng::Mpu6050::new(RefCellDevice::new(&bus), ADDRESS);
    let mut other = RefCellDevice::new(&bus);

    imu.verify_identity().unwrap();
    assert!(other.write(0x50, &[0]).is_err(), "no device at 0x50");
    imu.verify_identity().unwrap();
}

/// Checks the error messages.
#[test]
fn errors_display_their_cause() {
    let bus: Error<ErrorKind> = Error::Bus(ErrorKind::ArbitrationLoss);

    assert_eq!(
        Error::<ErrorKind>::UnexpectedDevice(0x70).to_string(),
        "WHO_AM_I is 0x70, not 0x68: not an MPU-6050 or MPU-6000"
    );
    assert!(bus.to_string().starts_with("the bus transfer failed"));
    assert_eq!(
        Error::<ErrorKind>::FifoOverflow.to_string(),
        "the FIFO overflowed: samples are lost"
    );
    assert_eq!(
        Error::<ErrorKind>::DmpVerify(0x0410).to_string(),
        "the DMP memory at 0x0410 reads back different"
    );
    assert_eq!(
        Error::<ErrorKind>::DmpAddress.to_string(),
        "the DMP memory transfer reaches past address 0x1fff"
    );
}
