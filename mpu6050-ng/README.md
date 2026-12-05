# InvenSense MPU-6050 and MPU-6000 Driver

[![Crates.io][crates-image]][crates-link]
[![Docs][docs-image]][docs-link]
[![Build Status][build-image]][build-link]
[![Safety Dance][safety-image]][safety-link]
[![MSRV][msrv-image]][crates-link]
[![EUPL 1.2 licensed][license-eupl-image]][license-eupl-link]
[![Apache 2.0 licensed][license-apache-image]][license-apache-link]
[![MIT licensed][license-mit-image]][license-mit-link]

> A platform-agnostic `no_std` driver for the InvenSense MPU-6050 and MPU-6000
> accelerometers and gyroscopes, on I²C and SPI, blocking and async.

> **Status:** runs on hardware: an MPU-6050 module on an ESP32-C3, on I²C at 100 kHz, with
> `init` and `read_sample` paced by the data-ready interrupt. SPI, the FIFO, the self-test,
> calibration, the motion interrupt, cycle mode and DMP access are tested against a behavioral
> model of the chip only.

With `i2c` and `delay` from your HAL (not runnable here, as it needs the hardware):

```rust,ignore
use mpu6050_ng::{Config, Mpu6050, registers::DEFAULT_DEVICE_ADDRESS};

let mut imu = Mpu6050::new(i2c, DEFAULT_DEVICE_ADDRESS);
imu.init(&Config::default(), &mut delay)?;   // 100 Hz, 44 Hz low-pass, ±2 g, ±250 °/s

if imu.data_ready()? {
    let sample = imu.read_sample()?;          // accel_g, gyro_dps, temperature_celsius
}
```

For the MPU-6000 on SPI, `Mpu6050::new_spi(spi)` takes an `embedded_hal::spi::SpiDevice`;
the rest of the API is the same. The `async` feature adds the same API on
`embedded-hal-async` in `mpu6050_ng::asynch`.
`read`, `write` and `modify` give typed access to every register.

## What it does

- **Bring-up**: identity check, reset, wake-up, and range, filter and sample rate in one
  `Config`; `Config::set_sample_rate_hz` picks the divider for a rate in Hz.
- **Samples**: one 14-byte burst, raw or scaled to g, °/s and °C.
- **FIFO**: packets of any source combination, with overflow detection. After an overflow
  the data is misaligned, so the driver returns `Error::FifoOverflow` instead of garbage.
- **Self-test** against the factory trim of each axis, with the datasheet's ±14 % limit.
- **Calibration** into the hardware offset registers, so the device itself outputs
  corrected data, FIFO included.
- **Interrupts and low power**: the interrupt status, the motion interrupt, and the
  accelerometer cycle mode for wake on motion.
- **DMP access**: read and write the memory of the Digital Motion Processor, load a program
  with read-back verification, and read raw FIFO bytes. The crate ships no DMP program: the
  InvenSense images are proprietary. For orientation, fuse the samples on the host
  (Madgwick or Mahony).

The [examples](https://github.com/sunsided/mpu6050/tree/main/examples) run on a Raspberry Pi,
a Raspberry Pi Pico with Embassy, and an STM32F405 with an MPU-6000 on SPI.

## Platforms

The driver needs only the `embedded-hal` 1.0 `I2c` or `SpiDevice` trait, and `DelayNs`. It does not allocate
and does not use atomics.

| Platform | Driver | Bus and delay |
|----------|--------|---------------|
| Bare-metal HALs: `esp-hal`, `stm32f4xx-hal`, `rp2040-hal`, `rp235x-hal`, `nrf-hal`, `atsamd-hal` | `Mpu6050` | The HAL's blocking I²C or SPI peripheral and delay |
| Embassy: `embassy-stm32`, `embassy-rp`, `embassy-nrf`, `esp-hal` in async mode | `asynch::Mpu6050` | The async I²C or SPI driver and `embassy_time::Delay` |
| RTIC | Either | The HAL's types |
| Linux, such as a Raspberry Pi: `linux-embedded-hal` | `Mpu6050` | `I2cdev` and `Delay` |

CI builds the driver for Cortex-M0+ (`thumbv6m-none-eabi`), Cortex-M4F
(`thumbv7em-none-eabihf`) and RISC-V (`riscv32imc-unknown-none-elf`). `task build:xtensa`
builds it for the Xtensa ESP32. To share the bus with other devices, use `embedded-hal-bus`,
or `embassy-embedded-hal::shared_bus` for the async driver.

## Wiring

On I²C, connect `SDA`, `SCL`, `VCC` and `GND`. The address is `0x68` with `AD0` low and
`0x69` with `AD0` high. On SPI (MPU-6000 only), connect `SCLK`, `SDI`, `SDO`, `/CS`, `VCC`
and `GND`, and run the bus in mode 0 or 3 at up to 1 MHz. `INT` is optional: by default it
pulses high for each new sample.

## Sources

| Fact | Source |
|------|--------|
| Registers, fields and reset values | InvenSense MPU-6000/MPU-6050 Register Map and Descriptions, revision 4.0 |
| Self-test formulas | Register map, `SELF_TEST` registers |
| Self-test tolerance, cycle mode currents, gyroscope start-up time | InvenSense MPU-6000/MPU-6050 Product Specification |
| Offset registers `XA_OFFS_*`, `XG_OFFS_USR*` | InvenSense application note "MPU Hardware Offset Registers"; InvenSense Motion Driver |
| DMP registers `BANK_SEL` to `PRGM_START_L`, `DMP_EN`, `DMP_RST`, `DMP_INT` | InvenSense Motion Driver 6.12 (`inv_mpu.c`); i2cdevlib. See [the DMP research](https://github.com/sunsided/mpu6050/blob/main/docs/research/dmp.md) |

## Features

| Feature | Default | Effect |
|---------|---------|--------|
| `async` | off | Adds the async driver in `mpu6050_ng::asynch`, on `embedded-hal-async` |
| `defmt` | off | Implements `defmt::Format` for all public types |

## MSRV

Rust 1.85. Raising it is not a breaking change; the changelog names it.

## License

Copyright © 2026 Markus Mayer

Triple licensed under your choice of either of:

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](https://github.com/sunsided/mpu6050/blob/main/LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0, ([LICENSE-APACHE](https://github.com/sunsided/mpu6050/blob/main/LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](https://github.com/sunsided/mpu6050/blob/main/LICENSE-MIT) or http://opensource.org/licenses/MIT)

## Contributing

See [CONTRIBUTING.md](https://github.com/sunsided/mpu6050/blob/main/CONTRIBUTING.md). Unless you explicitly state otherwise, any
contribution intentionally submitted for inclusion in this work by you shall be triple
licensed as above, without any additional terms or conditions.

[crates-image]: https://img.shields.io/crates/v/mpu6050-ng
[crates-link]: https://crates.io/crates/mpu6050-ng
[docs-image]: https://docs.rs/mpu6050-ng/badge.svg
[docs-link]: https://docs.rs/mpu6050-ng/
[build-image]: https://github.com/sunsided/mpu6050/actions/workflows/ci.yml/badge.svg
[build-link]: https://github.com/sunsided/mpu6050/actions/workflows/ci.yml
[safety-image]: https://img.shields.io/badge/unsafe-forbidden-success.svg
[safety-link]: https://github.com/rust-secure-code/safety-dance/
[msrv-image]: https://img.shields.io/crates/msrv/mpu6050-ng
[license-eupl-image]: https://img.shields.io/badge/license-EUPL_1.2-blue.svg
[license-eupl-link]: https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12
[license-apache-image]: https://img.shields.io/badge/license-Apache_2.0-blue.svg
[license-apache-link]: https://www.apache.org/licenses/LICENSE-2.0
[license-mit-image]: https://img.shields.io/badge/license-MIT-blue.svg
[license-mit-link]: https://opensource.org/licenses/MIT
