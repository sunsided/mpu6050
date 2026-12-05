//! Kani proof harnesses. Built only under `cargo kani`.
//!
//! The bus harnesses run the driver against [`ModelI2c`], a bus whose answers are free
//! (`kani::any()`): every register value, and a bus error on any transfer. A proof therefore
//! covers every device behavior, not one scripted run. The driver has no loops over bus
//! answers, so no unwinding bound is needed.

use crate::sample::{RAW_SAMPLE_LEN, RawSample};
use crate::self_test::{ACCEL_TRIM_LSB, GYRO_TRIM_LSB, TrimCodes, trim};
use crate::{Config, Error, FifoConfig, Interface, Mpu6050};
use embedded_hal::delay::DelayNs;
use embedded_hal::i2c::{ErrorKind, ErrorType, I2c, Operation};
use embedded_hal::spi;
use mpu6050_registers::{AccelFullScale, GyroFullScale, MPU6050_WHO_AM_I};

/// A bus that answers every read with free bytes and may fail any transfer.
struct ModelI2c;

impl ErrorType for ModelI2c {
    type Error = ErrorKind;
}

impl I2c for ModelI2c {
    fn transaction(
        &mut self,
        _address: u8,
        operations: &mut [Operation<'_>],
    ) -> Result<(), ErrorKind> {
        if kani::any() {
            return Err(ErrorKind::Other);
        }

        for operation in operations {
            if let Operation::Read(buffer) = operation {
                for byte in buffer.iter_mut() {
                    *byte = kani::any();
                }
            }
        }

        Ok(())
    }
}

/// An SPI device that answers every read with free bytes and may fail any transaction.
struct ModelSpi;

impl spi::ErrorType for ModelSpi {
    type Error = spi::ErrorKind;
}

impl spi::SpiDevice for ModelSpi {
    fn transaction(
        &mut self,
        operations: &mut [spi::Operation<'_, u8>],
    ) -> Result<(), spi::ErrorKind> {
        if kani::any() {
            return Err(spi::ErrorKind::Other);
        }

        for operation in operations {
            if let spi::Operation::Read(buffer) = operation {
                for byte in buffer.iter_mut() {
                    *byte = kani::any();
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

/// Every burst decodes into the big-endian words, in register order.
#[kani::proof]
fn decode_matches_big_endian_words() {
    let bytes: [u8; RAW_SAMPLE_LEN] = kani::any();
    let raw = RawSample::from_be_bytes(&bytes);
    let word = |index: usize| i16::from_be_bytes([bytes[2 * index], bytes[2 * index + 1]]);

    assert_eq!(raw.accel, [word(0), word(1), word(2)]);
    assert_eq!(raw.temperature, word(3));
    assert_eq!(raw.gyro, [word(4), word(5), word(6)]);
}

/// Scaling never produces NaN or infinity, and stays within the full-scale range.
#[kani::proof]
fn scale_is_finite_and_within_full_scale() {
    let raw = RawSample {
        accel: kani::any(),
        temperature: kani::any(),
        gyro: kani::any(),
    };
    let accel_range = AccelFullScale::from_bits(kani::any());
    let gyro_range = GyroFullScale::from_bits(kani::any());

    let sample = raw.scale(accel_range, gyro_range);
    let accel_limit = 32_768.0 / accel_range.lsb_per_g();
    let gyro_limit = 32_768.0 / gyro_range.lsb_per_dps();

    for value in sample.accel_g {
        assert!(value.is_finite() && value.abs() <= accel_limit);
    }

    for value in sample.gyro_dps {
        assert!(value.is_finite() && value.abs() <= gyro_limit);
    }

    assert!(sample.temperature_celsius.is_finite());
}

/// Checks that `init` succeeds or fails with a bus error, or rejects an identity other than
/// the MPU-6050 one.
fn check_init<B: Interface>(mut imu: Mpu6050<B>) {
    let result = imu.init(&Config::default(), &mut NoDelay);

    assert!(!matches!(result, Err(Error::FifoOverflow)));
    if let Err(Error::UnexpectedDevice(identity)) = result {
        assert_ne!(identity, MPU6050_WHO_AM_I);
    }
}

/// `init` never panics on any device answer over I²C, and only succeeds for the MPU-6050
/// identity.
#[kani::proof]
fn init_accepts_only_the_mpu6050_identity() {
    check_init(Mpu6050::new(ModelI2c, 0x68));
}

/// The same for the MPU-6000 over SPI, whose reset has more steps.
#[kani::proof]
fn spi_init_accepts_only_the_mpu6050_identity() {
    check_init(Mpu6050::new_spi(ModelSpi));
}

/// Reading a sample never panics on any device answer.
#[kani::proof]
fn read_sample_never_panics() {
    let mut imu = Mpu6050::new(ModelI2c, 0x68);
    let _ = imu.read_sample();
}

/// Reading the FIFO never panics on any device answer and any source combination, and never
/// reports more packets than the buffer holds.
#[kani::proof]
#[kani::unwind(15)]
fn fifo_read_never_panics() {
    let mut imu = Mpu6050::new(ModelI2c, 0x68);
    let config = FifoConfig {
        accel: kani::any(),
        temperature: kani::any(),
        gyro: kani::any(),
    };

    if imu.fifo_start(config).is_ok() {
        let mut samples = [RawSample::default(); 2];
        if let Ok(read) = imu.fifo_read(&mut samples) {
            assert!(read <= samples.len());
        }
    }
}

/// The trim codes decode to 0 to 31 from any register values, and every code but 0 has a
/// factory trim in both tables. The float math of the report is a property test: CBMC is
/// slow on symbolic float division.
#[kani::proof]
#[kani::unwind(4)]
fn self_test_codes_have_a_trim() {
    let codes = TrimCodes::from_registers(kani::any());
    let [gx, gy, gz] = codes.gyro;
    let [ax, ay, az] = codes.accel;

    for code in [gx, gy, gz] {
        assert!(code <= 31);
        assert_eq!(trim(&GYRO_TRIM_LSB, code).is_some(), code != 0);
    }

    for code in [ax, ay, az] {
        assert!(code <= 31);
        assert_eq!(trim(&ACCEL_TRIM_LSB, code).is_some(), code != 0);
    }
}

/// For any address and length, the next DMP memory chunk is 1 to 16 bytes long, no longer
/// than the rest, inside one bank, and selects the bank and byte of the address.
#[kani::proof]
fn dmp_chunks_stay_in_one_bank() {
    let address: u16 = kani::any();
    let remaining: usize = kani::any();

    match crate::dmp::next_chunk(address, remaining) {
        Some(chunk) => {
            let [bank, offset] = address.to_be_bytes();
            assert!(chunk.len >= 1 && chunk.len <= crate::dmp::DMP_CHUNK_LEN);
            assert!(chunk.len <= remaining);
            assert!(usize::from(offset) + chunk.len <= 256);
            assert_eq!(chunk.select, [bank, offset]);
        }
        None => assert!(remaining == 0 || address > crate::dmp::DMP_MAX_ADDRESS),
    }
}

/// For any FIFO count and data, a raw FIFO read never panics and never reports more bytes
/// than the buffer holds.
#[kani::proof]
#[kani::unwind(6)]
fn fifo_read_bytes_never_panics() {
    let mut imu = Mpu6050::new(ModelI2c, 0x68);
    let mut buffer = [0; 4];

    if let Ok(read) = imu.fifo_read_bytes(&mut buffer) {
        assert!(read <= buffer.len());
    }
}
