//! Fuzzes the driver against a device whose registers hold arbitrary bytes.
//!
//! The input fills the register file of the model: a clone, a faulty device or a corrupted
//! bus can return anything. The driver must never panic, must reject any `WHO_AM_I` but
//! `0x68` without writing, and must decode every burst into the big-endian words.

#![no_main]

use core::cell::RefCell;
use libfuzzer_sys::fuzz_target;
use mpu6050_ng::{Config, Error, Mpu6050};
use mpu6050_sim::{FakeDelay, FakeI2c, Mpu6050Model};

/// Address of `ACCEL_XOUT_H`, the first of the 14 data registers.
const ACCEL_XOUT_H: usize = 0x3B;

/// Address of `WHO_AM_I`.
const WHO_AM_I: u8 = 0x75;

/// Returns a model whose registers hold `registers`, from address 0 on.
fn model_with(registers: &[u8]) -> RefCell<Mpu6050Model> {
    let mut model = Mpu6050Model::new();
    for (register, &value) in (0..=u8::MAX).zip(registers) {
        model.set_register(register, value);
    }

    RefCell::new(model)
}

/// Checks that a burst read returns the big-endian words of the data registers.
fn check_burst(model: &RefCell<Mpu6050Model>) {
    let expected: Vec<i16> = (0..7)
        .map(|word| {
            let register = u8::try_from(ACCEL_XOUT_H + 2 * word).unwrap();
            let model = model.borrow();
            i16::from_be_bytes([model.register(register), model.register(register + 1)])
        })
        .collect();
    let raw = Mpu6050::new(FakeI2c::new(model), 0x68).read_raw().unwrap();

    assert_eq!(&expected[..3], raw.accel);
    assert_eq!(expected[3], raw.temperature);
    assert_eq!(&expected[4..], raw.gyro);
}

/// Runs the bring-up and checks the identity rule.
fn check_init(model: &RefCell<Mpu6050Model>) {
    let identity = model.borrow().register(WHO_AM_I);
    let mut imu = Mpu6050::new(FakeI2c::new(model), 0x68);
    let result = imu.init(&Config::default(), &mut FakeDelay::new(model));

    if identity == 0x68 {
        assert_eq!(result, Ok(()));
    } else {
        assert_eq!(result, Err(Error::UnexpectedDevice(identity)));
        assert_eq!(model.borrow().writes(), []);
    }

    imu.data_ready().unwrap();
    imu.read_sample().unwrap();
}

fuzz_target!(|registers: &[u8]| {
    let model = model_with(registers);
    check_burst(&model);
    check_init(&model);
});
