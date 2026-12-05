//! Bus adapters between the driver and an I²C or SPI bus.
//!
//! The MPU-6050 has I²C only. The MPU-6000 has the same registers, on I²C or SPI. The driver
//! accesses registers through [`I2cInterface`] or [`SpiInterface`]; the blocking and the
//! async `Interface` traits implement the transfers.

/// Seals the interface traits: only the adapters of this crate implement them.
pub(crate) mod sealed {
    /// Implemented by the bus adapters of this crate only.
    pub trait Sealed {}
}

/// Bit 7 of the first SPI byte: set for a read, clear for a write.
pub(crate) const SPI_READ: u8 = 0x80;

/// The device on an I²C bus, at a 7-bit address.
#[derive(Debug)]
pub struct I2cInterface<I> {
    /// The bus.
    pub(crate) i2c: I,
    /// The 7-bit device address.
    pub(crate) address: u8,
}

/// The MPU-6000 on an SPI bus. The MPU-6050 has no SPI.
///
/// The `SpiDevice` owns the chip select. Configure it for SPI mode 0 or 3, most significant
/// bit first, at up to 1 MHz: the MPU-6000 accepts register writes at up to 1 MHz only.
/// Reads of the sensor and interrupt registers work at up to 20 MHz.
#[derive(Debug)]
pub struct SpiInterface<S> {
    /// The bus device, with its chip select.
    pub(crate) spi: S,
}

impl<I> sealed::Sealed for I2cInterface<I> {}

impl<S> sealed::Sealed for SpiInterface<S> {}
