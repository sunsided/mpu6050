//! FIFO configuration and packet decoding.
//!
//! The FIFO holds 1024 bytes. At each sample, the device appends one packet: the enabled
//! sources in register order, accelerometer, then temperature, then gyroscope, each value big
//! endian. When the FIFO is full, the device drops the oldest *bytes*, not packets. The data
//! after an overflow therefore starts in the middle of a packet, and no read can find the
//! packet boundaries again. The driver refuses to read then:
//! [`Error::FifoOverflow`](crate::Error::FifoOverflow) until the next `fifo_start`.

use crate::sample::RawSample;
use mpu6050_registers::FifoEn;

/// Capacity of the FIFO, in bytes.
pub const FIFO_SIZE: u16 = 1024;

/// Length of the longest packet: accelerometer, temperature and gyroscope.
pub(crate) const MAX_PACKET_LEN: usize = 14;

/// The sensor data that the FIFO collects at each sample.
///
/// The gyroscope axes go in together. For other combinations, or for the data of the
/// auxiliary I²C master, write [`FifoEn`] and read `FIFO_R_W` yourself.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct FifoConfig {
    /// All three accelerometer axes: 6 bytes per packet.
    pub accel: bool,
    /// The temperature: 2 bytes per packet.
    pub temperature: bool,
    /// All three gyroscope axes: 6 bytes per packet.
    pub gyro: bool,
}

impl FifoConfig {
    /// Accelerometer and gyroscope: 12-byte packets, 85 packets fit in the FIFO.
    pub const ACCEL_GYRO: Self = Self {
        accel: true,
        temperature: false,
        gyro: true,
    };

    /// Accelerometer, temperature and gyroscope: 14-byte packets, 73 packets fit in the FIFO.
    pub const ALL: Self = Self {
        accel: true,
        temperature: true,
        gyro: true,
    };

    /// Returns the number of bytes per packet: 0 to 14.
    #[must_use]
    pub const fn packet_len(self) -> usize {
        // 6 bytes for the accelerometer, 2 for the temperature, 6 for the gyroscope.
        match (self.accel, self.temperature, self.gyro) {
            (false, false, false) => 0,
            (false, true, false) => 2,
            (true, false, false) | (false, false, true) => 6,
            (true, true, false) | (false, true, true) => 8,
            (true, false, true) => 12,
            (true, true, true) => 14,
        }
    }

    /// Returns the `FIFO_EN` register value for these sources.
    pub(crate) const fn fifo_en(self) -> FifoEn {
        FifoEn::new()
            .with_accel_fifo_en(self.accel)
            .with_temp_fifo_en(self.temperature)
            .with_xg_fifo_en(self.gyro)
            .with_yg_fifo_en(self.gyro)
            .with_zg_fifo_en(self.gyro)
    }
}

impl RawSample {
    /// Decodes one FIFO packet of `config`. The sources that `config` leaves out read 0.
    ///
    /// `packet` must be [`FifoConfig::packet_len`] bytes long. Missing bytes read as 0.
    pub(crate) fn from_fifo_packet(config: FifoConfig, packet: &[u8]) -> Self {
        let mut words = packet.chunks_exact(2).map(|pair| match *pair {
            [high, low] => i16::from_be_bytes([high, low]),
            _ => 0,
        });
        let mut next = || words.next().unwrap_or(0);
        let mut sample = Self::default();

        if config.accel {
            sample.accel = [next(), next(), next()];
        }

        if config.temperature {
            sample.temperature = next();
        }

        if config.gyro {
            sample.gyro = [next(), next(), next()];
        }

        sample
    }
}
