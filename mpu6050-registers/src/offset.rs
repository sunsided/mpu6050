//! Hardware offset registers.
//!
//! The register map (revision 4.0) does not list these registers. The InvenSense application
//! note "MPU Hardware Offset Registers" describes them, and the InvenSense Motion Driver uses
//! them. The device adds each offset to the output of its axis, before the data registers and
//! the FIFO.
//!
//! - Accelerometer offsets are 16-bit, big endian, at [`ACCEL_OFFSET_LSB_PER_G`] (the ±16 g
//!   scale). The device sets them to factory values at power-up and reset. Bit 0 of each low
//!   byte is reserved: a write must keep its value.
//! - Gyroscope offsets are 16-bit, big endian, at [`GYRO_OFFSET_LSB_PER_DPS`] (the
//!   ±1000 °/s scale). They are 0 after power-up and reset.

/// Sensitivity of the accelerometer offset registers, in LSB per g.
pub const ACCEL_OFFSET_LSB_PER_G: f32 = 2048.0;

/// Sensitivity of the gyroscope offset registers, in LSB per °/s.
pub const GYRO_OFFSET_LSB_PER_DPS: f32 = 32.8;

byte_register!(
    /// `XA_OFFS_H` (0x06): accelerometer X offset, bits 15 to 8.
    XaOffsH,
    0x06,
    writable_register
);

byte_register!(
    /// `XA_OFFS_L_TC` (0x07): accelerometer X offset, bits 7 to 0. Bit 0 is reserved: keep its value.
    XaOffsLTc,
    0x07,
    writable_register
);

byte_register!(
    /// `YA_OFFS_H` (0x08): accelerometer Y offset, bits 15 to 8.
    YaOffsH,
    0x08,
    writable_register
);

byte_register!(
    /// `YA_OFFS_L_TC` (0x09): accelerometer Y offset, bits 7 to 0. Bit 0 is reserved: keep its value.
    YaOffsLTc,
    0x09,
    writable_register
);

byte_register!(
    /// `ZA_OFFS_H` (0x0A): accelerometer Z offset, bits 15 to 8.
    ZaOffsH,
    0x0A,
    writable_register
);

byte_register!(
    /// `ZA_OFFS_L_TC` (0x0B): accelerometer Z offset, bits 7 to 0. Bit 0 is reserved: keep its value.
    ZaOffsLTc,
    0x0B,
    writable_register
);

byte_register!(
    /// `XG_OFFS_USRH` (0x13): gyroscope X offset, bits 15 to 8.
    XgOffsUsrH,
    0x13,
    writable_register
);

byte_register!(
    /// `XG_OFFS_USRL` (0x14): gyroscope X offset, bits 7 to 0.
    XgOffsUsrL,
    0x14,
    writable_register
);

byte_register!(
    /// `YG_OFFS_USRH` (0x15): gyroscope Y offset, bits 15 to 8.
    YgOffsUsrH,
    0x15,
    writable_register
);

byte_register!(
    /// `YG_OFFS_USRL` (0x16): gyroscope Y offset, bits 7 to 0.
    YgOffsUsrL,
    0x16,
    writable_register
);

byte_register!(
    /// `ZG_OFFS_USRH` (0x17): gyroscope Z offset, bits 15 to 8.
    ZgOffsUsrH,
    0x17,
    writable_register
);

byte_register!(
    /// `ZG_OFFS_USRL` (0x18): gyroscope Z offset, bits 7 to 0.
    ZgOffsUsrL,
    0x18,
    writable_register
);
