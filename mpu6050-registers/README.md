# InvenSense MPU-6050 Registers

[![Crates.io][crates-image]][crates-link]
[![Docs][docs-image]][docs-link]
[![Build Status][build-image]][build-link]
[![Safety Dance][safety-image]][safety-link]
[![MSRV][msrv-image]][crates-link]
[![EUPL 1.2 licensed][license-eupl-image]][license-eupl-link]
[![Apache 2.0 licensed][license-apache-image]][license-apache-link]
[![MIT licensed][license-mit-image]][license-mit-link]

> A typed map of the InvenSense MPU-6050 accelerometer and gyroscope registers.

Each register is a type with its address and named fields, built on
[`hardware-registers`](https://crates.io/crates/hardware-registers). The defaults are the
reset values of the register map, revision 4.0.

```rust
use mpu6050_registers::{ClockSource, PwrMgmt1, Register};

let wake = PwrMgmt1::new().with_sleep(false).with_clksel(ClockSource::PllGyroX);
assert_eq!((PwrMgmt1::ADDRESS, u8::from(wake)), (0x6B, 0x01));
```

See also the [`mpu6050-ng`](https://crates.io/crates/mpu6050-ng) driver.

## Features

| Feature | Default | Effect |
|---------|---------|--------|
| `defmt` | off | Implements `defmt::Format` for all registers and field types |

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

[crates-image]: https://img.shields.io/crates/v/mpu6050-registers
[crates-link]: https://crates.io/crates/mpu6050-registers
[docs-image]: https://docs.rs/mpu6050-registers/badge.svg
[docs-link]: https://docs.rs/mpu6050-registers/
[build-image]: https://github.com/sunsided/mpu6050/actions/workflows/ci.yml/badge.svg
[build-link]: https://github.com/sunsided/mpu6050/actions/workflows/ci.yml
[safety-image]: https://img.shields.io/badge/unsafe-forbidden-success.svg
[safety-link]: https://github.com/rust-secure-code/safety-dance/
[msrv-image]: https://img.shields.io/crates/msrv/mpu6050-registers
[license-eupl-image]: https://img.shields.io/badge/license-EUPL_1.2-blue.svg
[license-eupl-link]: https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12
[license-apache-image]: https://img.shields.io/badge/license-Apache_2.0-blue.svg
[license-apache-link]: https://www.apache.org/licenses/LICENSE-2.0
[license-mit-image]: https://img.shields.io/badge/license-MIT-blue.svg
[license-mit-link]: https://opensource.org/licenses/MIT
