//! FIFO registers.

use bitfield_struct::bitfield;

/// `FIFO_EN` (0x23): sensor data that goes into the FIFO.
///
/// The FIFO also needs [`UserCtrl::fifo_en`](crate::UserCtrl::fifo_en). Data goes in at the
/// sample rate, in register order.
#[bitfield(u8)]
#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct FifoEn {
    /// `SLV0_FIFO_EN`: external sensor data of I²C slave 0.
    pub slv0_fifo_en: bool,
    /// `SLV1_FIFO_EN`: external sensor data of I²C slave 1.
    pub slv1_fifo_en: bool,
    /// `SLV2_FIFO_EN`: external sensor data of I²C slave 2.
    pub slv2_fifo_en: bool,
    /// `ACCEL_FIFO_EN`: all three accelerometer axes.
    pub accel_fifo_en: bool,
    /// `ZG_FIFO_EN`: gyroscope Z axis.
    pub zg_fifo_en: bool,
    /// `YG_FIFO_EN`: gyroscope Y axis.
    pub yg_fifo_en: bool,
    /// `XG_FIFO_EN`: gyroscope X axis.
    pub xg_fifo_en: bool,
    /// `TEMP_FIFO_EN`: temperature.
    pub temp_fifo_en: bool,
}

writable_register!(FifoEn, 0x23);

byte_register!(
    /// `FIFO_COUNTH` (0x72): bits 15 to 8 of the number of bytes in the FIFO.
    ///
    /// Read this register before [`FifoCountL`]: reading the high byte latches both.
    FifoCountH,
    0x72,
    readable_register
);

byte_register!(
    /// `FIFO_COUNTL` (0x73): bits 7 to 0 of the number of bytes in the FIFO.
    FifoCountL,
    0x73,
    readable_register
);

byte_register!(
    /// `FIFO_R_W` (0x74): reads the next byte from the FIFO, or writes one byte to it.
    ///
    /// A read from an empty FIFO returns the last byte again.
    FifoRW,
    0x74,
    writable_register
);
