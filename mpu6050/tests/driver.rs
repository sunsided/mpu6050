//! Tests of the driver against a simulated register file.

use core::convert::Infallible;
use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::{ErrorType, I2c, Operation, SevenBitAddress};
use mpu6050_ng::{Config, Error, Mpu6050};

/// Device address that the tests use.
const ADDRESS: u8 = 0x68;

/// A simulated MPU-6050: a register file with an address pointer that counts up.
struct FakeDevice {
    /// Register values, by address.
    registers: [u8; 128],
    /// Register writes in order, as (address, value).
    writes: Vec<(u8, u8)>,
}

impl FakeDevice {
    /// Creates a device with the reset values of the register map.
    fn new() -> Self {
        let mut device = Self {
            registers: [0; 128],
            writes: Vec::new(),
        };
        device.reset();

        device
    }

    /// Sets all registers to their reset values.
    fn reset(&mut self) {
        self.registers = [0; 128];
        self.registers[0x6B] = 0x40;
        self.registers[0x75] = 0x68;
    }

    /// Writes one register, and resets the device on `DEVICE_RESET`.
    fn write_register(&mut self, address: u8, value: u8) {
        self.writes.push((address, value));

        if address == 0x6B && value & 0x80 != 0 {
            self.reset();
        } else {
            self.registers[usize::from(address)] = value;
        }
    }
}

impl ErrorType for FakeDevice {
    type Error = Infallible;
}

impl I2c<SevenBitAddress> for FakeDevice {
    fn transaction(
        &mut self,
        address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), Self::Error> {
        assert_eq!(
            address, ADDRESS,
            "the driver must use the configured address"
        );
        let mut pointer = 0;

        for operation in operations {
            match operation {
                Operation::Write(bytes) => {
                    let (&first, data) = bytes.split_first().expect("a write holds an address");
                    pointer = first;
                    for &value in data {
                        self.write_register(pointer, value);
                        pointer += 1;
                    }
                }
                Operation::Read(buffer) => {
                    for byte in buffer.iter_mut() {
                        *byte = self.registers[usize::from(pointer)];
                        pointer += 1;
                    }
                }
            }
        }

        Ok(())
    }
}

/// A delay that returns at once.
struct NoDelay;

impl DelayNs for NoDelay {
    fn delay_ns(&mut self, _ns: u32) {}
}

/// Checks that `init` writes the bring-up sequence in the documented order.
#[test]
fn init_writes_the_bring_up_sequence() {
    let mut imu = Mpu6050::new(FakeDevice::new(), ADDRESS);
    imu.init(&Config::default(), &mut NoDelay)
        .expect("the fake bus has no errors");

    let device = imu.release();
    assert_eq!(
        device.writes,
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
    assert_eq!(Config::default().sample_rate_hz(), 100);
}

/// Checks that `init` stops before any write if the identity is wrong.
#[test]
fn init_rejects_another_device() {
    let mut device = FakeDevice::new();
    device.registers[0x75] = 0x70;
    let mut imu = Mpu6050::new(device, ADDRESS);

    let result = imu.init(&Config::default(), &mut NoDelay);

    assert_eq!(result, Err(Error::UnexpectedDevice(0x70)));
    assert_eq!(imu.release().writes, []);
}

/// Checks the decoding and scaling of a burst read.
#[test]
fn read_sample_decodes_big_endian_values() {
    let mut device = FakeDevice::new();
    let data: [u8; 14] = [
        0x40, 0x00, // accel X: 16384 = 1 g
        0xC0, 0x00, // accel Y: -16384 = -1 g
        0x00, 0x00, // accel Z: 0
        0x00, 0x00, // temperature: 36.53 °C
        0x00, 0x83, // gyro X: 131 = 1 °/s
        0xFF, 0x7D, // gyro Y: -131 = -1 °/s
        0x05, 0x1E, // gyro Z: 1310 = 10 °/s
    ];
    device.registers[0x3B..0x3B + 14].copy_from_slice(&data);
    let mut imu = Mpu6050::new(device, ADDRESS);

    let raw = imu.read_raw().expect("the fake bus has no errors");
    let sample = imu.read_sample().expect("the fake bus has no errors");

    assert_eq!(raw.accel, [16_384, -16_384, 0]);
    assert_eq!(raw.gyro, [131, -131, 1_310]);
    assert_eq!(sample.accel_g, [1.0, -1.0, 0.0]);
    assert_eq!(sample.gyro_dps, [1.0, -1.0, 10.0]);
    assert!((sample.temperature_celsius - 36.53).abs() < 1e-4);
}

/// Checks the data-ready flag and register access by type.
#[test]
fn data_ready_and_modify() {
    let mut device = FakeDevice::new();
    device.registers[0x3A] = 0x01;
    let mut imu = Mpu6050::new(device, ADDRESS);

    assert!(imu.data_ready().expect("the fake bus has no errors"));
    imu.modify(|pin: mpu6050_ng::registers::IntPinCfg| pin.with_i2c_bypass_en(true))
        .expect("the fake bus has no errors");

    assert_eq!(imu.release().registers[0x37], 0x02);
}
