//! Sensor data registers.
//!
//! Each 16-bit value is a big-endian two's complement number: the `_H` register holds bits 15 to
//! 8, the `_L` register bits 7 to 0. Read all registers of a sample in one burst, starting at
//! [`AccelXoutH`]: the device updates them together, between bursts only.

byte_register!(
    /// `ACCEL_XOUT_H` (0x3B): accelerometer X, bits 15 to 8.
    AccelXoutH,
    0x3B,
    readable_register
);

byte_register!(
    /// `ACCEL_XOUT_L` (0x3C): accelerometer X, bits 7 to 0.
    AccelXoutL,
    0x3C,
    readable_register
);

byte_register!(
    /// `ACCEL_YOUT_H` (0x3D): accelerometer Y, bits 15 to 8.
    AccelYoutH,
    0x3D,
    readable_register
);

byte_register!(
    /// `ACCEL_YOUT_L` (0x3E): accelerometer Y, bits 7 to 0.
    AccelYoutL,
    0x3E,
    readable_register
);

byte_register!(
    /// `ACCEL_ZOUT_H` (0x3F): accelerometer Z, bits 15 to 8.
    AccelZoutH,
    0x3F,
    readable_register
);

byte_register!(
    /// `ACCEL_ZOUT_L` (0x40): accelerometer Z, bits 7 to 0.
    AccelZoutL,
    0x40,
    readable_register
);

byte_register!(
    /// `TEMP_OUT_H` (0x41): temperature, bits 15 to 8.
    ///
    /// Temperature in °C = value / [`TEMPERATURE_LSB_PER_CELSIUS`](crate::TEMPERATURE_LSB_PER_CELSIUS)
    /// \+ [`TEMPERATURE_OFFSET_CELSIUS`](crate::TEMPERATURE_OFFSET_CELSIUS).
    TempOutH,
    0x41,
    readable_register
);

byte_register!(
    /// `TEMP_OUT_L` (0x42): temperature, bits 7 to 0.
    TempOutL,
    0x42,
    readable_register
);

byte_register!(
    /// `GYRO_XOUT_H` (0x43): gyroscope X, bits 15 to 8.
    GyroXoutH,
    0x43,
    readable_register
);

byte_register!(
    /// `GYRO_XOUT_L` (0x44): gyroscope X, bits 7 to 0.
    GyroXoutL,
    0x44,
    readable_register
);

byte_register!(
    /// `GYRO_YOUT_H` (0x45): gyroscope Y, bits 15 to 8.
    GyroYoutH,
    0x45,
    readable_register
);

byte_register!(
    /// `GYRO_YOUT_L` (0x46): gyroscope Y, bits 7 to 0.
    GyroYoutL,
    0x46,
    readable_register
);

byte_register!(
    /// `GYRO_ZOUT_H` (0x47): gyroscope Z, bits 15 to 8.
    GyroZoutH,
    0x47,
    readable_register
);

byte_register!(
    /// `GYRO_ZOUT_L` (0x48): gyroscope Z, bits 7 to 0.
    GyroZoutL,
    0x48,
    readable_register
);

/// Declares the `EXT_SENS_DATA_xx` registers.
macro_rules! ext_sens_data {
    ($($type:ident = $addr:expr, $index:literal;)+) => {
        $(
            byte_register!(
                #[doc = concat!("`EXT_SENS_DATA_", $index, "` (", stringify!($addr), "): byte ", $index, " of the external sensor data.")]
                ///
                /// The auxiliary I²C master fills these registers in slave order. See
                /// [`I2cSlv0Ctrl`](crate::I2cSlv0Ctrl).
                $type,
                $addr,
                readable_register
            );
        )+
    };
}

ext_sens_data! {
    ExtSensData00 = 0x49, "00";
    ExtSensData01 = 0x4A, "01";
    ExtSensData02 = 0x4B, "02";
    ExtSensData03 = 0x4C, "03";
    ExtSensData04 = 0x4D, "04";
    ExtSensData05 = 0x4E, "05";
    ExtSensData06 = 0x4F, "06";
    ExtSensData07 = 0x50, "07";
    ExtSensData08 = 0x51, "08";
    ExtSensData09 = 0x52, "09";
    ExtSensData10 = 0x53, "10";
    ExtSensData11 = 0x54, "11";
    ExtSensData12 = 0x55, "12";
    ExtSensData13 = 0x56, "13";
    ExtSensData14 = 0x57, "14";
    ExtSensData15 = 0x58, "15";
    ExtSensData16 = 0x59, "16";
    ExtSensData17 = 0x5A, "17";
    ExtSensData18 = 0x5B, "18";
    ExtSensData19 = 0x5C, "19";
    ExtSensData20 = 0x5D, "20";
    ExtSensData21 = 0x5E, "21";
    ExtSensData22 = 0x5F, "22";
    ExtSensData23 = 0x60, "23";
}
