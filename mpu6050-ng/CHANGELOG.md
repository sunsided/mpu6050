# Changelog

All notable changes to this project will be documented in this file.
This project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Blocking driver on `embedded-hal` and async driver on `embedded-hal-async` (`async` feature),
  generated from one source.
- Bring-up with identity check, reset and `Config`; samples raw and in physical units; typed
  `read`, `write` and `modify` for every register.
- `Error` implements `Display` and `core::error::Error`, and is `#[non_exhaustive]`.
