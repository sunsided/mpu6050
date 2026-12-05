//! Property tests of the sample path: the burst decode against `i16::from_be_bytes`, the
//! FIFO packet decode for every source combination, and the scaling for every range.

use core::cell::RefCell;
use mpu6050_ng::registers::{AccelFullScale, GyroFullScale};
use mpu6050_ng::{FifoConfig, Mpu6050, RawSample};
use mpu6050_sim::{FakeI2c, Mpu6050Model};
use proptest::prelude::*;

/// Address of `ACCEL_XOUT_H`, the first of the 14 data registers.
const ACCEL_XOUT_H: u8 = 0x3B;

/// Returns any accelerometer range.
fn accel_range() -> impl Strategy<Value = AccelFullScale> {
    prop_oneof![
        Just(AccelFullScale::G2),
        Just(AccelFullScale::G4),
        Just(AccelFullScale::G8),
        Just(AccelFullScale::G16),
    ]
}

/// Returns any gyroscope range.
fn gyro_range() -> impl Strategy<Value = GyroFullScale> {
    prop_oneof![
        Just(GyroFullScale::Dps250),
        Just(GyroFullScale::Dps500),
        Just(GyroFullScale::Dps1000),
        Just(GyroFullScale::Dps2000),
    ]
}

/// Returns any raw sample.
fn raw_sample() -> impl Strategy<Value = RawSample> {
    (any::<[i16; 3]>(), any::<i16>(), any::<[i16; 3]>()).prop_map(|(accel, temperature, gyro)| {
        RawSample {
            accel,
            temperature,
            gyro,
        }
    })
}

/// Returns any combination of FIFO sources.
fn fifo_config() -> impl Strategy<Value = FifoConfig> {
    any::<[bool; 3]>().prop_map(|[accel, temperature, gyro]| FifoConfig {
        accel,
        temperature,
        gyro,
    })
}

/// Returns the full-scale value of a range, as the magnitude of `i16::MIN` in its unit.
fn full_scale(lsb_per_unit: f32) -> f32 {
    32_768.0 / lsb_per_unit
}

proptest! {
    /// Every burst decodes into the big-endian words in register order.
    #[test]
    fn burst_decodes_big_endian_words(bytes in any::<[u8; 14]>()) {
        let mut model = Mpu6050Model::new();
        for (register, &byte) in (ACCEL_XOUT_H..).zip(&bytes) {
            model.set_register(register, byte);
        }

        let model = RefCell::new(model);
        let raw = Mpu6050::new(FakeI2c::new(&model), 0x68).read_raw().unwrap();

        let words: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|pair| i16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        prop_assert_eq!(&raw.accel[..], &words[..3]);
        prop_assert_eq!(raw.temperature, words[3]);
        prop_assert_eq!(&raw.gyro[..], &words[4..]);
    }

    /// Every FIFO packet decodes into the sample that the device collected, with the left-out
    /// sources at 0, for every source combination.
    #[test]
    fn fifo_packets_decode_for_every_source_combination(
        config in fifo_config(),
        samples in prop::collection::vec(raw_sample(), 1..10),
    ) {
        let mut model = Mpu6050Model::new();
        model.set_register(0x6B, 0);
        let model = RefCell::new(model);
        let mut imu = Mpu6050::new(FakeI2c::new(&model), 0x68);
        imu.fifo_start(config).unwrap();
        for sample in &samples {
            model.borrow_mut().set_sample(sample.accel, sample.temperature, sample.gyro);
        }

        let mut read = vec![RawSample::default(); samples.len()];
        let count = imu.fifo_read(&mut read).unwrap();

        let expected_count = if config.packet_len() == 0 { 0 } else { samples.len() };
        prop_assert_eq!(count, expected_count);
        for (read, sample) in read.iter().zip(&samples).take(count) {
            prop_assert_eq!(read.accel, if config.accel { sample.accel } else { [0; 3] });
            prop_assert_eq!(read.temperature, if config.temperature { sample.temperature } else { 0 });
            prop_assert_eq!(read.gyro, if config.gyro { sample.gyro } else { [0; 3] });
        }
    }

    /// Scaled values are finite, keep the sign of the raw value, and stay within full scale.
    #[test]
    fn scaled_values_stay_within_full_scale(
        raw in raw_sample(),
        accel in accel_range(),
        gyro in gyro_range(),
    ) {
        let sample = raw.scale(accel, gyro);
        let accel_limit = full_scale(accel.lsb_per_g());
        let gyro_limit = full_scale(gyro.lsb_per_dps());

        for (value, raw) in sample.accel_g.into_iter().zip(raw.accel) {
            prop_assert!(value.is_finite() && value.abs() <= accel_limit);
            prop_assert_eq!(value.signum() < 0.0, raw < 0);
        }

        for (value, raw) in sample.gyro_dps.into_iter().zip(raw.gyro) {
            prop_assert!(value.is_finite() && value.abs() <= gyro_limit);
            prop_assert_eq!(value.signum() < 0.0, raw < 0);
        }

        // The datasheet range is -40 to 85 °C; the formula spans about -60 to 133 °C.
        prop_assert!((-60.0..=133.0).contains(&sample.temperature_celsius));
    }
}
