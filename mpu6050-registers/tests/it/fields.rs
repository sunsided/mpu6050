//! Exhaustive checks of the field enums: every register byte decodes, and encoding the decoded
//! value gives back the field bits. A read followed by a write back never changes a register.

use mpu6050_registers::{
    AccelFullScale, ClockSource, DlpfConfig, ExtSync, GyroFullScale, I2cMasterClock, WakeFrequency,
};

/// Checks `from_bits` then `into_bits` for every byte, against the field mask.
macro_rules! assert_round_trips {
    ($($name:ident: $mask:expr),+ $(,)?) => {
        $(
            for byte in u8::MIN..=u8::MAX {
                assert_eq!(
                    $name::from_bits(byte).into_bits(),
                    byte & $mask,
                    "{} must keep the field bits of {byte:#04x}",
                    stringify!($name),
                );
            }
        )+
    };
}

/// Checks every field enum.
#[test]
fn field_enums_round_trip_every_byte() {
    assert_round_trips!(
        ExtSync: 0b111,
        DlpfConfig: 0b111,
        ClockSource: 0b111,
        GyroFullScale: 0b11,
        AccelFullScale: 0b11,
        WakeFrequency: 0b11,
        I2cMasterClock: 0b1111,
    );
}
