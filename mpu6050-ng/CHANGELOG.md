# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-05

[0.1.0]: https://github.com/sunsided/mpu6050/releases/tag/v0.1.0

### Added

- Blocking driver on `embedded-hal` and async driver on `embedded-hal-async` (`async` feature),
  generated from one source.
- Bring-up with identity check, reset and `Config`; samples raw and in physical units; typed
  `read`, `write` and `modify` for every register.
- `Error` implements `Display` and `core::error::Error`, and is `#[non_exhaustive]`.
