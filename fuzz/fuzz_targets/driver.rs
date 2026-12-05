//! Fuzzes the driver against a device whose registers hold arbitrary bytes.
//!
//! The input fills the register file of the model: a clone, a faulty device or a corrupted
//! bus can return anything. The driver must never panic, must reject any `WHO_AM_I` but
//! `0x68` without writing, and must decode every burst into the big-endian words. The same
//! input also goes through the FIFO as samples: the driver must return them in order, or
//! report the overflow once they exceed 1024 bytes.

#![no_main]

use core::cell::RefCell;
use libfuzzer_sys::fuzz_target;
use mpu6050_ng::{Config, Error, FifoConfig, Mpu6050, RawSample};
use mpu6050_sim::{FakeDelay, FakeI2c, Mpu6050Model};

/// Address of `ACCEL_XOUT_H`, the first of the 14 data registers.
const ACCEL_XOUT_H: usize = 0x3B;

/// Address of `WHO_AM_I`.
const WHO_AM_I: u8 = 0x75;

/// Address of `USER_CTRL`.
const USER_CTRL: u8 = 0x6A;

/// `USER_CTRL.I2C_IF_DIS`: an MPU-6000 with this bit set ignores I²C.
const I2C_IF_DIS: u8 = 0x10;

/// Returns a model whose registers hold `registers`, from address 0 on. `I2C_IF_DIS` stays
/// clear: with it, the device leaves the I²C bus, and every transfer fails by design.
fn model_with(registers: &[u8]) -> RefCell<Mpu6050Model> {
    let mut model = Mpu6050Model::new();
    for (register, &value) in (0..=u8::MAX).zip(registers) {
        model.set_register(register, value);
    }

    let user_ctrl = model.register(USER_CTRL);
    model.set_register(USER_CTRL, user_ctrl & !I2C_IF_DIS);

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
    imu.self_test(&mut FakeDelay::new(model)).unwrap();
}

/// Feeds `bytes` as samples through the FIFO and checks that they come back in order.
fn check_fifo(bytes: &[u8]) {
    let model = model_with(&[]);
    model.borrow_mut().set_register(0x6B, 0);
    let mut imu = Mpu6050::new(FakeI2c::new(&model), 0x68);
    imu.fifo_start(FifoConfig::ALL).unwrap();

    let words: Vec<i16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| i16::from_be_bytes(pair))
        .collect();
    let sent: Vec<RawSample> = words
        .as_chunks::<7>()
        .0
        .iter()
        .map(|&[ax, ay, az, temperature, gx, gy, gz]| RawSample {
            accel: [ax, ay, az],
            temperature,
            gyro: [gx, gy, gz],
        })
        .collect();
    for sample in &sent {
        model
            .borrow_mut()
            .set_sample(sample.accel, sample.temperature, sample.gyro);
    }

    let mut received = vec![RawSample::default(); sent.len()];
    let result = imu.fifo_read(&mut received);

    if sent.len() * 14 >= 1024 {
        assert_eq!(result, Err(Error::FifoOverflow));
    } else {
        assert_eq!(result, Ok(sent.len()));
        assert_eq!(received, sent);
    }
}

fuzz_target!(|registers: &[u8]| {
    let model = model_with(registers);
    check_burst(&model);
    check_init(&model);
    check_fifo(registers);
});
