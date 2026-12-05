# InvenSense MPU-6050 IMU

[![Build Status](https://github.com/sunsided/mpu6050/workflows/Rust/badge.svg)](https://github.com/sunsided/mpu6050/actions)
[![codecov](https://codecov.io/gh/sunsided/mpu6050/graph/badge.svg)](https://codecov.io/gh/sunsided/mpu6050)

> Platform-agnostic Rust support for the InvenSense MPU-6050 accelerometer and gyroscope.

> **Status:** tested against a behavioral model of the chip only, not yet on hardware.

| Crate                                    | Description                                              |
|------------------------------------------|----------------------------------------------------------|
| [`mpu6050-registers`](mpu6050-registers) | A typed map of the MPU-6050's registers.                 |
| [`mpu6050-ng`](mpu6050-ng)               | A blocking and async `embedded-hal` driver.              |
| [`mpu6050-sim`](mpu6050-sim)             | A behavioral model for host tests. Not published.        |

```mermaid
flowchart LR
    hal[embedded-hal /<br/>embedded-hal-async] --> ng[mpu6050-ng]
    regs[mpu6050-registers] --> ng
    regs --> sim[mpu6050-sim]
    fake[fake-bus] --> sim
    sim -. tests, doctests, fuzzing .-> ng
```

The driver is `mpu6050-ng` because the `mpu6050` name on crates.io belongs to an older,
unrelated crate.

```sh
task ci            # all checks, tests, embedded builds and the MSRV check
task build:xtensa  # the Xtensa ESP32 build; needs the esp toolchain
```

## Releasing

Both crates share one version. From `main`, with the changes listed under
`## [Unreleased]` in each crate's `CHANGELOG.md`:

```sh
cargo release <patch|minor|major>            # dry run
cargo release <patch|minor|major> --execute
```

This pushes the tag `vX.Y.Z`. The release workflow then publishes both crates to crates.io and
creates a GitHub Release with the `.crate` files.

## License

Copyright © 2026 Markus Mayer

Triple licensed under your choice of either of:

- European Union Public Licence, Version 1.2, ([LICENSE-EUPL](LICENSE-EUPL)
  or https://joinup.ec.europa.eu/collection/eupl/eupl-text-eupl-12)
- Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)
