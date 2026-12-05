# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/sunsided/mpu6050/compare/v0.2.0...v0.3.0) - 2026-12-05

### Changed

- [**breaking**] The `registers` re-export is `mpu6050-registers` on `hardware-registers` 0.5.
  `REGISTER_ADDRESS` and `Backing` of its registers now come from `hardware_registers::Register`
  instead of `I2CRegister`, so `I2CRegister::REGISTER_ADDRESS` and `I2CRegister::Backing` paths
  no longer resolve.

## [0.2.0](https://github.com/sunsided/mpu6050/compare/mpu6050-ng-v0.1.0...mpu6050-ng-v0.2.0) - 2026-12-05

### Added

- Add DMP memory access and raw FIFO reads
- Add examples for Linux, the Pico with Embassy, and an STM32F4 on SPI
- Add the motion interrupt, cycle mode and the interrupt status
- Add Config::set_sample_rate_hz
- Add offset calibration through the hardware offset registers
- Add a self-test against the factory trim
- Add FIFO reads with overflow detection
- Add SPI support for the MPU-6000
- Add fault injection to the MPU-6050 model
- Add property tests, a fuzz target and Kani proofs
- Add REUSE metadata and SPDX license texts

### Changed

- Document the register address range of the bus interface
- Latch a FIFO overflow for raw FIFO reads too
- Enable the safety-critical lints and fix their findings
- Move the integration tests under tests/it
- Switch releases from cargo-release to release-plz
- Use absolute links in the READMEs and add their missing sections
- Render mermaid diagrams on docs.rs and test the README examples

### Fixed

- Correct the hardware status in the READMEs

## [0.1.0] - 2026-12-05

[0.1.0]: https://github.com/sunsided/mpu6050/releases/tag/v0.1.0

### Added

- Blocking driver on `embedded-hal` and async driver on `embedded-hal-async` (`async` feature),
  generated from one source.
- Bring-up with identity check, reset and `Config`; samples raw and in physical units; typed
  `read`, `write` and `modify` for every register.
- `Error` implements `Display` and `core::error::Error`, and is `#[non_exhaustive]`.
