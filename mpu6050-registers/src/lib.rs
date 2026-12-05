//! # MPU-6050 registers
//!
//! A typed map of all registers in the MPU-6000/MPU-6050 register map, revision 4.0, plus two
//! groups that the map does not list: the hardware offset registers (see [`XaOffsH`]) and the
//! DMP registers (see [`BankSel`]).
//! Each register is a type with its address and its fields. Registers with fields use
//! [`bitfield_struct`]. Registers that hold one byte of a larger value wrap a `u8`.
//!
//! The registers have no banks; only the DMP memory behind [`MemRW`] has. All registers can be read. Registers that the map marks as read-only
//! do not implement [`WritableRegister`].
//!
//! ## Wire format
//!
//! Register addresses and values are 8 bits. A write sends the address, then the value. A
//! read writes the address, then reads with a repeated start. Longer transfers move to the
//! next address after each byte, so one read of 14 bytes from [`AccelXoutH`] returns the
//! accelerometer, temperature and gyroscope values, each big endian.
//!
//! ```
//! use mpu6050_registers::{ClockSource, GyroConfig, GyroFullScale, PwrMgmt1, Register};
//!
//! // Wake up with the X gyroscope PLL as clock: write 0x01 to PWR_MGMT_1 (0x6B).
//! let wake = PwrMgmt1::new().with_sleep(false).with_clksel(ClockSource::PllGyroX);
//! assert_eq!((PwrMgmt1::ADDRESS, u8::from(wake)), (0x6B, 0x01));
//!
//! let range = GyroConfig::new().with_fs_sel(GyroFullScale::Dps2000);
//! assert_eq!(u8::from(range), 0x18);
//! assert_eq!(GyroFullScale::Dps2000.lsb_per_dps(), 16.4);
//! ```

#![no_std]
#![forbid(unsafe_code)]
// Enables the `doc_cfg` feature when the `docsrs` configuration attribute is defined.
#![cfg_attr(docsrs, feature(doc_cfg))]

/// Exports commonly used traits.
pub mod prelude {
    pub use crate::{Register, WritableRegister};
    pub use hardware_registers::i2c::*;
    pub use hardware_registers::register_address::RegisterAddress8;
    pub use hardware_registers::sizes::R1;
    pub use hardware_registers::{FromBits, HardwareRegister, ToBits, WritableHardwareRegister};
}

/// Implements the `hardware-registers` bit conversions for a type that converts from and to `u8`.
macro_rules! bit_conversions {
    ($type:ident) => {
        impl $crate::prelude::ToBits for $type {
            type Target = u8;

            #[inline]
            fn to_bits(&self) -> Self::Target {
                (*self).into()
            }
        }

        impl $crate::prelude::FromBits<u8> for $type {
            #[inline]
            fn from_bits(value: u8) -> Self {
                value.into()
            }

            #[inline]
            fn from_bits_ref(value: &u8) -> Self {
                (*value).into()
            }
        }
    };
}

/// Implements [`Register`] and the `hardware-registers` I²C traits for a readable register.
macro_rules! readable_register {
    ($type:ident, $addr:expr) => {
        impl $crate::Register for $type {
            const ADDRESS: u8 = $addr;
        }

        impl $crate::prelude::HardwareRegister<$crate::prelude::R1> for $type {}

        impl ::hardware_registers::Register<$crate::prelude::RegisterAddress8, $crate::prelude::R1>
            for $type
        {
            type Backing = u8;

            const REGISTER_ADDRESS: $crate::prelude::RegisterAddress8 =
                $crate::prelude::RegisterAddress8::new($addr);
        }

        impl
            $crate::prelude::I2CRegister<
                $crate::prelude::DeviceAddress7,
                $crate::prelude::RegisterAddress8,
                $crate::prelude::R1,
            > for $type
        {
            const DEFAULT_DEVICE_ADDRESS: $crate::prelude::DeviceAddress7 =
                $crate::prelude::DeviceAddress7::new($crate::DEFAULT_DEVICE_ADDRESS);
        }

        bit_conversions!($type);
    };
}

/// Implements [`WritableRegister`] and the readable traits for a read/write register.
macro_rules! writable_register {
    ($type:ident, $addr:expr) => {
        readable_register!($type, $addr);
        impl $crate::prelude::WritableHardwareRegister<$crate::prelude::R1> for $type {}
        impl $crate::WritableRegister for $type {}
    };
}

/// Declares a register that holds one byte without fields, and makes it readable or writable.
macro_rules! byte_register {
    ($(#[$meta:meta])* $type:ident, $addr:expr, $access:ident) => {
        $(#[$meta])*
        #[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub struct $type(pub u8);

        impl From<u8> for $type {
            #[inline]
            fn from(value: u8) -> Self {
                Self(value)
            }
        }

        impl From<$type> for u8 {
            #[inline]
            fn from(value: $type) -> Self {
                value.0
            }
        }

        $access!($type, $addr);
    };
}

mod config;
mod data;
mod dmp;
mod fifo;
mod i2c_master;
mod interrupt;
mod offset;
mod power;
mod types;

pub use config::*;
pub use data::*;
pub use dmp::*;
pub use fifo::*;
pub use i2c_master::*;
pub use interrupt::*;
pub use offset::*;
pub use power::*;
pub use types::*;

/// Doctests for the code examples in README.md (not part of the API).
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
mod readme_doctests {}

/// The I²C bus address with the `AD0` pin low. Most breakout boards pull `AD0` low.
pub const DEFAULT_DEVICE_ADDRESS: u8 = 0x68;

/// The I²C bus address with the `AD0` pin high.
pub const ALTERNATIVE_DEVICE_ADDRESS: u8 = 0x69;

/// The value of the [`WhoAmI`] register. It does not change with the `AD0` pin.
pub const MPU6050_WHO_AM_I: u8 = 0x68;

/// Temperature sensitivity, in LSB per °C.
pub const TEMPERATURE_LSB_PER_CELSIUS: f32 = 340.0;

/// The temperature at which the temperature output reads `0`, in °C.
pub const TEMPERATURE_OFFSET_CELSIUS: f32 = 36.53;

/// Gyroscope output rate without the digital low-pass filter, in Hz.
///
/// With the filter on ([`DlpfConfig`] 1 to 6), the rate is [`FILTERED_GYRO_RATE_HZ`].
pub const UNFILTERED_GYRO_RATE_HZ: u32 = 8_000;

/// Gyroscope output rate with the digital low-pass filter on, in Hz.
pub const FILTERED_GYRO_RATE_HZ: u32 = 1_000;

/// A register of the device, addressable over I²C.
///
/// Every register of the device can be read.
pub trait Register:
    prelude::ReadableI2CRegister8<prelude::DeviceAddress7> + Copy + From<u8> + Into<u8>
{
    /// The register address.
    const ADDRESS: u8;
}

/// A register that can be written.
pub trait WritableRegister:
    prelude::WritableI2CRegister8<prelude::DeviceAddress7> + Register
{
}
