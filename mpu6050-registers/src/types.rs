//! Value types used in register fields.
//!
//! Every type converts from any bit pattern. Codes that the register map marks as reserved
//! stay in a `Reserved` variant, so a read and a write back never change a register.

/// Declares a field enum with const `into_bits` and `from_bits` and a `Reserved` variant.
macro_rules! field_enum {
    (
        $(#[$meta:meta])*
        $name:ident, $mask:expr, {
            $( $(#[$vmeta:meta])* $variant:ident = $value:expr ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub enum $name {
            $( $(#[$vmeta])* $variant, )+
            /// A code that the register map marks as reserved. Holds the raw field value.
            Reserved(u8),
        }

        impl $name {
            /// Converts the value into its register representation.
            #[must_use]
            pub const fn into_bits(self) -> u8 {
                match self {
                    $( Self::$variant => $value, )+
                    Self::Reserved(bits) => bits & $mask,
                }
            }

            /// Converts the lowest bits of a register value into this type.
            #[must_use]
            pub const fn from_bits(value: u8) -> Self {
                match value & $mask {
                    $( $value => Self::$variant, )+
                    bits => Self::Reserved(bits),
                }
            }
        }
    };
}

/// Declares a field enum that uses all codes of its field, with const `into_bits` and
/// `from_bits`.
macro_rules! complete_enum {
    (
        $(#[$meta:meta])*
        $name:ident, $mask:expr, {
            $( $(#[$vmeta:meta])* $variant:ident = $value:expr ),+ ;
            $(#[$lmeta:meta])* $last:ident = $last_value:expr $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        pub enum $name {
            $( $(#[$vmeta])* $variant, )+
            $(#[$lmeta])* $last,
        }

        impl $name {
            /// Converts the value into its register representation.
            #[must_use]
            pub const fn into_bits(self) -> u8 {
                match self {
                    $( Self::$variant => $value, )+
                    Self::$last => $last_value,
                }
            }

            /// Converts the lowest bits of a register value into this type.
            #[must_use]
            pub const fn from_bits(value: u8) -> Self {
                match value & $mask {
                    $( $value => Self::$variant, )+
                    _ => Self::$last,
                }
            }
        }
    };
}

complete_enum!(
    /// Data register that receives the sampled `FSYNC` pin level in its lowest bit
    /// (`EXT_SYNC_SET`).
    ExtSync, 0b111, {
        /// The `FSYNC` input is off. The default.
        Disabled = 0,
        /// `TEMP_OUT_L` bit 0.
        TempOutL = 1,
        /// `GYRO_XOUT_L` bit 0.
        GyroXoutL = 2,
        /// `GYRO_YOUT_L` bit 0.
        GyroYoutL = 3,
        /// `GYRO_ZOUT_L` bit 0.
        GyroZoutL = 4,
        /// `ACCEL_XOUT_L` bit 0.
        AccelXoutL = 5,
        /// `ACCEL_YOUT_L` bit 0.
        AccelYoutL = 6;
        /// `ACCEL_ZOUT_L` bit 0.
        AccelZoutL = 7,
    }
);

field_enum!(
    /// Digital low-pass filter setting for the accelerometer and gyroscope (`DLPF_CFG`).
    ///
    /// The values are the accelerometer bandwidth. The gyroscope bandwidth is almost the same.
    /// With [`DlpfConfig::Hz260`], the gyroscope runs at 8 kHz, otherwise at 1 kHz.
    DlpfConfig, 0b111, {
        /// 260 Hz, no delay. Gyroscope: 256 Hz, 0.98 ms, 8 kHz. The default.
        Hz260 = 0,
        /// 184 Hz, 2.0 ms. Gyroscope: 188 Hz, 1.9 ms.
        Hz184 = 1,
        /// 94 Hz, 3.0 ms. Gyroscope: 98 Hz, 2.8 ms.
        Hz94 = 2,
        /// 44 Hz, 4.9 ms. Gyroscope: 42 Hz, 4.8 ms.
        Hz44 = 3,
        /// 21 Hz, 8.5 ms. Gyroscope: 20 Hz, 8.3 ms.
        Hz21 = 4,
        /// 10 Hz, 13.8 ms. Gyroscope: 10 Hz, 13.4 ms.
        Hz10 = 5,
        /// 5 Hz, 19.0 ms. Gyroscope: 5 Hz, 18.6 ms.
        Hz5 = 6,
    }
);

impl DlpfConfig {
    /// Gyroscope output rate before the sample rate divider, in Hz.
    ///
    /// The sample rate is this value divided by `1 + SMPLRT_DIV`. A reserved code gives the
    /// unfiltered rate, as the register map says.
    #[must_use]
    pub const fn gyro_rate_hz(self) -> u32 {
        match self {
            Self::Hz260 | Self::Reserved(_) => crate::UNFILTERED_GYRO_RATE_HZ,
            _ => crate::FILTERED_GYRO_RATE_HZ,
        }
    }
}

complete_enum!(
    /// Gyroscope full-scale range (`FS_SEL`).
    GyroFullScale, 0b11, {
        /// ±250 °/s. The default.
        Dps250 = 0,
        /// ±500 °/s.
        Dps500 = 1,
        /// ±1000 °/s.
        Dps1000 = 2;
        /// ±2000 °/s.
        Dps2000 = 3,
    }
);

impl GyroFullScale {
    /// Sensitivity, in LSB per °/s.
    #[must_use]
    pub const fn lsb_per_dps(self) -> f32 {
        match self {
            Self::Dps250 => 131.0,
            Self::Dps500 => 65.5,
            Self::Dps1000 => 32.8,
            Self::Dps2000 => 16.4,
        }
    }
}

complete_enum!(
    /// Accelerometer full-scale range (`AFS_SEL`).
    AccelFullScale, 0b11, {
        /// ±2 g. The default.
        G2 = 0,
        /// ±4 g.
        G4 = 1,
        /// ±8 g.
        G8 = 2;
        /// ±16 g.
        G16 = 3,
    }
);

impl AccelFullScale {
    /// Sensitivity, in LSB per g.
    #[must_use]
    pub const fn lsb_per_g(self) -> f32 {
        match self {
            Self::G2 => 16_384.0,
            Self::G4 => 8_192.0,
            Self::G8 => 4_096.0,
            Self::G16 => 2_048.0,
        }
    }
}

field_enum!(
    /// Clock source (`CLKSEL`).
    ///
    /// A gyroscope PLL is more stable than the internal oscillator, and is the recommended source.
    ClockSource, 0b111, {
        /// Internal 8 MHz oscillator. The default.
        Internal8MHz = 0,
        /// PLL with the X axis gyroscope as reference.
        PllGyroX = 1,
        /// PLL with the Y axis gyroscope as reference.
        PllGyroY = 2,
        /// PLL with the Z axis gyroscope as reference.
        PllGyroZ = 3,
        /// PLL with an external 32.768 kHz reference.
        PllExternal32kHz = 4,
        /// PLL with an external 19.2 MHz reference.
        PllExternal19MHz = 5,
        /// Stops the clock and keeps the timing generator in reset.
        Stopped = 7,
    }
);

complete_enum!(
    /// Wake-up frequency in the accelerometer-only low-power mode (`LP_WAKE_CTRL`).
    WakeFrequency, 0b11, {
        /// 1.25 Hz. The default.
        Hz1_25 = 0,
        /// 5 Hz.
        Hz5 = 1,
        /// 20 Hz.
        Hz20 = 2;
        /// 40 Hz.
        Hz40 = 3,
    }
);

complete_enum!(
    /// Clock of the auxiliary I²C master (`I2C_MST_CLK`): the 8 MHz clock divided by a value
    /// from 16 to 31.
    I2cMasterClock, 0b1111, {
        /// 348 kHz (divider 23). The default.
        KHz348 = 0,
        /// 333 kHz (divider 24).
        KHz333 = 1,
        /// 320 kHz (divider 25).
        KHz320 = 2,
        /// 308 kHz (divider 26).
        KHz308 = 3,
        /// 296 kHz (divider 27).
        KHz296 = 4,
        /// 286 kHz (divider 28).
        KHz286 = 5,
        /// 276 kHz (divider 29).
        KHz276 = 6,
        /// 267 kHz (divider 30).
        KHz267 = 7,
        /// 258 kHz (divider 31).
        KHz258 = 8,
        /// 500 kHz (divider 16).
        KHz500 = 9,
        /// 471 kHz (divider 17).
        KHz471 = 10,
        /// 444 kHz (divider 18).
        KHz444 = 11,
        /// 421 kHz (divider 19).
        KHz421 = 12,
        /// 400 kHz (divider 20).
        KHz400 = 13,
        /// 381 kHz (divider 21).
        KHz381 = 14;
        /// 364 kHz (divider 22).
        KHz364 = 15,
    }
);
