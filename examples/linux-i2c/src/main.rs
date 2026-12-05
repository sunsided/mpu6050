//! Reads an MPU-6050 on a Linux I²C bus, such as `/dev/i2c-1` on a Raspberry Pi.
//!
//! Runs the self-test, calibrates with the board flat (components up), then prints the FIFO
//! samples ten times per second. Run it with the bus device as argument:
//!
//! ```sh
//! cargo run --release -- /dev/i2c-1
//! ```

use linux_embedded_hal::{Delay, I2cdev};
use mpu6050_ng::registers::DEFAULT_DEVICE_ADDRESS;
use mpu6050_ng::{
    Config, Error, FifoConfig, Gravity, Mpu6050, RawSample, SELF_TEST_TOLERANCE_PERCENT,
};
use std::num::NonZeroU16;
use std::thread::sleep;
use std::time::Duration;

/// Samples that the calibration averages: 2 s at the default 100 Hz.
const CALIBRATION_SAMPLES: NonZeroU16 = NonZeroU16::new(200).expect("not zero");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/dev/i2c-1".into());
    let mut delay = Delay;
    let mut imu = Mpu6050::new(I2cdev::new(&path)?, DEFAULT_DEVICE_ADDRESS);

    imu.init(&Config::default(), &mut delay)?;
    let report = imu.self_test(&mut delay)?;
    println!("self-test: {report:?}");
    if !report.passed(SELF_TEST_TOLERANCE_PERCENT) {
        return Err("the self-test failed: the sensor is damaged".into());
    }

    println!("calibrating: keep the board flat and still");
    let offsets = imu.calibrate(Gravity::ZUp, CALIBRATION_SAMPLES, &mut delay)?;
    println!("offsets: {offsets:?}");

    imu.fifo_start(FifoConfig::ACCEL_GYRO)?;
    let mut batch = [RawSample::default(); 16];
    loop {
        sleep(Duration::from_millis(100));
        match imu.fifo_read(&mut batch) {
            Ok(count) => {
                for raw in batch.iter().take(count) {
                    let sample = imu.scale(raw);
                    println!(
                        "accel {:?} g, gyro {:?} °/s",
                        sample.accel_g, sample.gyro_dps
                    );
                }
            }
            Err(Error::FifoOverflow) => {
                eprintln!("the FIFO overflowed; restarting it");
                imu.fifo_start(FifoConfig::ACCEL_GYRO)?;
            }
            Err(error) => return Err(error.into()),
        }
    }
}
