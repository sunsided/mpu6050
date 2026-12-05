//! Fuzzes the driver against a device whose registers hold arbitrary bytes.
//!
//! The input fills the register file of the model: a clone, a faulty device or a corrupted
//! bus can return anything. The driver must never panic, must reject any `WHO_AM_I` but
//! `0x68` without writing, and must decode every burst into the big-endian words. The same
//! input also goes through the FIFO as samples: the driver must return them in order, or
//! report the overflow once they exceed 1024 bytes.

#![no_main]

use core::cell::RefCell;
use core::num::NonZeroU16;
use libfuzzer_sys::fuzz_target;
use mpu6050_ng::{Config, Error, FifoConfig, Gravity, Mpu6050, RawSample};
use mpu6050_sim::{FakeDelay, FakeI2c, Mpu6050Model};

/// Address of `ACCEL_XOUT_H`, the first of the 14 data registers.
const ACCEL_XOUT_H: usize = 0x3B;

/// Address of `WHO_AM_I`.
const WHO_AM_I: u8 = 0x75;

/// Address of `USER_CTRL`.
const USER_CTRL: u8 = 0x6A;

/// `USER_CTRL.I2C_IF_DIS`: an MPU-6000 with this bit set ignores I²C.
const I2C_IF_DIS: u8 = 0x10;

/// The offset registers: accelerometer `0x06` to `0x0B`, gyroscope `0x13` to `0x18`.
const OFFSET_REGISTERS: [u8; 12] = [
    0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18,
];

/// `GYRO_CONFIG` and `ACCEL_CONFIG`, whose bits 7 to 5 start the self-test.
const SELF_TEST_CONFIG_REGISTERS: [u8; 2] = [0x1B, 0x1C];

/// Returns a model whose registers hold `registers`, from address 0 on, with three
/// exceptions. `I2C_IF_DIS` stays clear: with it, the device leaves the I²C bus, and every
/// transfer fails by design. The offsets stay 0 and the self-test bits clear: the device adds
/// both to its outputs, and the burst check compares the outputs with the register file.
fn model_with(registers: &[u8]) -> RefCell<Mpu6050Model> {
    let mut model = Mpu6050Model::new();
    for (register, &value) in (0..=u8::MAX).zip(registers) {
        model.set_register(register, value);
    }

    let user_ctrl = model.register(USER_CTRL);
    model.set_register(USER_CTRL, user_ctrl & !I2C_IF_DIS);
    for register in OFFSET_REGISTERS {
        model.set_register(register, 0);
    }

    for register in SELF_TEST_CONFIG_REGISTERS {
        let config = model.register(register);
        model.set_register(register, config & 0x1F);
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
    imu.self_test(&mut FakeDelay::new(model)).unwrap();
    let samples = NonZeroU16::new(4).unwrap();
    imu.calibrate(Gravity::ZUp, samples, &mut FakeDelay::new(model))
        .unwrap();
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

/// Writes `bytes` after its first two (the address) to the DMP memory, and checks that they
/// read back, or that a transfer past the last bank fails.
fn check_dmp(bytes: &[u8]) {
    let Some(([high, low], data)) = bytes.split_first_chunk::<2>() else {
        return;
    };
    let address = u16::from_be_bytes([*high, *low]);
    let model = model_with(&[]);
    let mut imu = Mpu6050::new(FakeI2c::new(&model), 0x68);

    let result = imu.write_dmp_memory(address, data);

    if usize::from(address) + data.len() > 0x2000 {
        assert_eq!(result, Err(Error::DmpAddress));
        return;
    }

    assert_eq!(result, Ok(()));
    let mut read = vec![0; data.len()];
    imu.read_dmp_memory(address, &mut read).unwrap();
    assert_eq!(read, data);
}

fuzz_target!(|registers: &[u8]| {
    let model = model_with(registers);
    check_burst(&model);
    check_init(&model);
    check_fifo(registers);
    check_dmp(registers);
});
