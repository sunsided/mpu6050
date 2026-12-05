//! Driver errors.

use core::fmt;
use mpu6050_registers::MPU6050_WHO_AM_I;

/// An error of the driver. `E` is the error type of the I²C or SPI bus.
///
/// New variants are not a breaking change: the enum is `#[non_exhaustive]`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub enum Error<E> {
    /// The bus transfer failed. On I²C, a NACK of the address usually means wiring, power,
    /// or an `AD0` level that does not match the address.
    Bus(E),
    /// `WHO_AM_I` holds this value instead of [`MPU6050_WHO_AM_I`]. The device is not an
    /// MPU-6050 or MPU-6000, or it is a clone with a different identity. Use
    /// [`Mpu6050::read_sample`](crate::Mpu6050::read_sample) without
    /// [`init`](crate::Mpu6050::init) at your own risk.
    UnexpectedDevice(u8),
    /// The FIFO is full. Samples are lost, and the data no longer starts at a packet
    /// boundary. Call `fifo_start` to empty the FIFO and start again.
    FifoOverflow,
    /// A DMP memory transfer would reach past the last bank, address 0x1FFF.
    DmpAddress,
    /// The DMP memory reads back different from the program, in the chunk at this address.
    DmpVerify(u16),
}

impl<E> From<E> for Error<E> {
    fn from(error: E) -> Self {
        Self::Bus(error)
    }
}

impl<E: fmt::Debug> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bus(error) => write!(f, "the bus transfer failed: {error:?}"),
            Self::UnexpectedDevice(value) => write!(
                f,
                "WHO_AM_I is {value:#04x}, not {MPU6050_WHO_AM_I:#04x}: not an MPU-6050 or MPU-6000"
            ),
            Self::FifoOverflow => write!(f, "the FIFO overflowed: samples are lost"),
            Self::DmpAddress => write!(f, "the DMP memory transfer reaches past address 0x1fff"),
            Self::DmpVerify(address) => {
                write!(f, "the DMP memory at {address:#06x} reads back different")
            }
        }
    }
}

impl<E: fmt::Debug> core::error::Error for Error<E> {}
