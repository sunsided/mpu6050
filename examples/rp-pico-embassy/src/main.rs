//! Wake on motion with an MPU-6050 on a Raspberry Pi Pico, with Embassy and async I²C.
//!
//! Wiring: SDA on GP4, SCL on GP5, `INT` on GP6, 3.3 V and ground. The device samples the
//! accelerometer at 5 Hz in its low-power cycle mode; the motion interrupt wakes the task,
//! which logs one sample over defmt and re-arms. Flash and watch the log with probe-rs:
//!
//! ```sh
//! cargo run --release
//! ```

#![no_std]
#![no_main]

use defmt::info;
use embassy_executor::Spawner;
use embassy_rp::bind_interrupts;
use embassy_rp::gpio::{Input, Pull};
use embassy_rp::i2c::{self, I2c};
use embassy_rp::peripherals::I2C0;
use embassy_time::Delay;
use mpu6050_ng::asynch::Mpu6050;
use mpu6050_ng::registers::{DEFAULT_DEVICE_ADDRESS, IntPinCfg, WakeFrequency};
use mpu6050_ng::{Config, Error, I2cInterface};
use {defmt_rtt as _, panic_probe as _};

bind_interrupts!(
    /// Routes the I²C 0 interrupt to the async driver of embassy-rp.
    struct Irqs {
        I2C0_IRQ => i2c::InterruptHandler<I2C0>;
    }
);

/// Motion threshold, in mg.
const MOTION_THRESHOLD_MG: u16 = 40;

/// The device on I²C 0, with the async driver of embassy-rp.
type Imu = Mpu6050<I2cInterface<I2c<'static, I2C0, i2c::Async>>>;

/// Sets up I²C 0 and the interrupt pin, then spawns [`motion`].
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(embassy_rp::config::Config::default());
    let i2c = I2c::new_async(p.I2C0, p.PIN_5, p.PIN_4, Irqs, i2c::Config::default());
    let int_pin = Input::new(p.PIN_6, Pull::Down);
    let imu = Mpu6050::new(i2c, DEFAULT_DEVICE_ADDRESS);

    spawner.spawn(motion(imu, int_pin).expect("the task is spawned once"));
}

/// Runs [`wake_on_motion`] and stops with the error, if any.
#[embassy_executor::task]
async fn motion(mut imu: Imu, mut int_pin: Input<'static>) {
    if let Err(error) = wake_on_motion(&mut imu, &mut int_pin).await {
        defmt::panic!("MPU-6050: {}", error);
    }
}

/// Brings the device up for wake on motion, then logs one sample per motion event.
async fn wake_on_motion(imu: &mut Imu, int_pin: &mut Input<'_>) -> Result<(), Error<i2c::Error>> {
    let mut delay = Delay;
    imu.init(&Config::default(), &mut delay).await?;
    // Latch the pin until the status is read, so no edge is missed.
    imu.write(IntPinCfg::new().with_latch_int_en(true)).await?;
    imu.enable_motion_interrupt(MOTION_THRESHOLD_MG).await?;
    imu.enter_cycle_mode(WakeFrequency::Hz5).await?;
    info!("waiting for motion");

    loop {
        int_pin.wait_for_high().await;
        let status = imu.interrupt_status().await?;
        if status.mot_int() {
            let sample = imu.read_sample().await?;
            info!("motion: accel {} g", sample.accel_g);
        }
    }
}
