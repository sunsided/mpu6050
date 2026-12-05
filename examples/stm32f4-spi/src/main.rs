//! Reads an MPU-6000 on SPI with an STM32F405, the layout of many flight controllers.
//!
//! Wiring: SPI1 with SCK on PA5, MISO on PA6, MOSI on PA7, chip select on PA4. The device
//! samples at 1 kHz into its FIFO; the loop reads the FIFO every 10 ms and logs the latest
//! sample over defmt. Flash and watch the log with probe-rs:
//!
//! ```sh
//! cargo run --release
//! ```

#![no_std]
#![no_main]

use core::convert::Infallible;
use cortex_m_rt::entry;
use defmt::{Debug2Format, info, warn};
use embedded_hal_bus::spi::ExclusiveDevice;
use mpu6050_ng::registers::DlpfConfig;
use mpu6050_ng::{Config, Error, FifoConfig, Mpu6050, RawSample};
use stm32f4xx_hal::hal::delay::DelayNs;
use stm32f4xx_hal::hal::spi::SpiDevice;
use stm32f4xx_hal::pac;
use stm32f4xx_hal::prelude::*;
use stm32f4xx_hal::rcc::Config as ClockConfig;
use stm32f4xx_hal::spi::{Mode, Phase, Polarity, Spi};
use {defmt_rtt as _, panic_probe as _};

/// SPI mode 3, as most flight controller firmware drives the MPU-6000.
const MODE_3: Mode = Mode {
    polarity: Polarity::IdleHigh,
    phase: Phase::CaptureOnSecondTransition,
};

/// Sets up the clocks and SPI1, then runs the driver until an error stops it.
#[entry]
fn main() -> ! {
    let dp = pac::Peripherals::take().expect("taken once");
    let cp = cortex_m::Peripherals::take().expect("taken once");
    let mut rcc = dp.RCC.freeze(ClockConfig::hsi().sysclk(84.MHz()));
    let gpioa = dp.GPIOA.split(&mut rcc);
    let mut delay = cp.SYST.delay(&rcc.clocks);

    // The MPU-6000 takes register writes at up to 1 MHz.
    let pins = (Some(gpioa.pa5), Some(gpioa.pa6), Some(gpioa.pa7));
    let bus = Spi::new(dp.SPI1, pins, MODE_3, 1.MHz(), &mut rcc);
    let chip_select = gpioa.pa4.into_push_pull_output();
    let spi = ExclusiveDevice::new_no_delay(bus, chip_select).expect("GPIO is infallible");
    let mut imu = Mpu6050::new_spi(spi);

    let Err(error) = run(&mut imu, &mut delay);
    defmt::panic!("MPU-6000: {}", Debug2Format(&error));
}

/// Starts 1 kHz sampling into the FIFO, then logs the latest sample every 10 ms.
fn run<S: SpiDevice, D: DelayNs>(
    imu: &mut Mpu6050<mpu6050_ng::SpiInterface<S>>,
    delay: &mut D,
) -> Result<Infallible, Error<S::Error>> {
    let mut config = Config {
        filter: DlpfConfig::Hz184,
        ..Config::default()
    };
    let rate = config.set_sample_rate_hz(1_000);
    imu.init(&config, delay)?;
    imu.fifo_start(FifoConfig::ACCEL_GYRO)?;
    info!("sampling at {} Hz", rate);

    // 10 ms at 1 kHz is 10 packets; room for 16 covers jitter.
    let mut batch = [RawSample::default(); 16];
    loop {
        delay.delay_ms(10);
        match imu.fifo_read(&mut batch) {
            Ok(count) => {
                if let Some(raw) = count.checked_sub(1).and_then(|last| batch.get(last)) {
                    let sample = imu.scale(raw);
                    info!("{} samples, gyro {} °/s", count, sample.gyro_dps);
                }
            }
            Err(Error::FifoOverflow) => {
                warn!("the FIFO overflowed; restarting it");
                imu.fifo_start(FifoConfig::ACCEL_GYRO)?;
            }
            Err(error) => return Err(error),
        }
    }
}
