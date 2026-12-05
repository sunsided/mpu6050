# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.0](https://github.com/sunsided/mpu6050/compare/mpu6050-registers-v0.1.1...mpu6050-registers-v0.2.0) - 2026-12-05

### Changed

- [**breaking**] Updated to `hardware-registers` 0.5. `REGISTER_ADDRESS` and `Backing` now come
  from `hardware_registers::Register` instead of `I2CRegister`, so
  `I2CRegister::REGISTER_ADDRESS` and `I2CRegister::Backing` paths no longer resolve.

## [0.1.1](https://github.com/sunsided/mpu6050/compare/mpu6050-registers-v0.1.0...mpu6050-registers-v0.1.1) - 2026-12-05

### Added

- Add the DMP registers and bits
- Add the hardware offset registers
- Add property tests, a fuzz target and Kani proofs
- Add REUSE metadata and SPDX license texts

### Changed

- Move the integration tests under tests/it
- Switch releases from cargo-release to release-plz
- Use absolute links in the READMEs and add their missing sections
- Render mermaid diagrams on docs.rs and test the README examples

## [0.1.0] - 2026-12-05

[0.1.0]: https://github.com/sunsided/mpu6050/releases/tag/v0.1.0

### Added

- All registers of the MPU-6000/MPU-6050 register map, revision 4.0, with their reset values.
