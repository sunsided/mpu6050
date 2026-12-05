//! Driver tests against the behavioral model.
//!
//! Every test in [`driver_tests!`] runs against the blocking driver and, with the `async`
//! feature, against the async driver. Test bodies call the driver through `aw!(…)`, which
//! awaits the call in the async variant.

use core::cell::RefCell;
use embedded_hal::i2c::{ErrorKind, NoAcknowledgeSource};
use mpu6050_ng::registers::{AccelFullScale, IntPinCfg};
use mpu6050_ng::{Config, Error};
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
}
