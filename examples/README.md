# Examples

Each example is a separate Cargo workspace, so its HAL dependencies stay out of the driver's
lock file and MSRV. Its `.cargo/config.toml` selects the target, so `cargo build --release`
inside the directory builds it. The embedded examples flash and print their defmt log with
[probe-rs](https://probe.rs): `cargo run --release`.

| Example | Board | Bus | Shows | Flash | RAM |
|---|---|---|---|---|---|
| [`linux-i2c`](https://github.com/sunsided/mpu6050/tree/main/examples/linux-i2c) | Raspberry Pi or any Linux I²C bus | I²C, blocking | self-test, calibration, FIFO | n/a | n/a |
| [`rp-pico-embassy`](https://github.com/sunsided/mpu6050/tree/main/examples/rp-pico-embassy) | Raspberry Pi Pico (RP2040) | I²C, async (Embassy) | wake on motion in cycle mode | 19.6 KB | 1.7 KB |
| [`stm32f4-spi`](https://github.com/sunsided/mpu6050/tree/main/examples/stm32f4-spi) | STM32F405 flight controller | SPI, blocking (MPU-6000) | 1 kHz FIFO reads | 14.8 KB | 1.1 KB |

Flash and RAM are `llvm-size` text and data plus bss of the release build, with LTO and
`opt-level = "s"`, including the HAL, the runtime and defmt. CI builds every example and
reports these sizes in the job summary; `task examples` does the same locally.
