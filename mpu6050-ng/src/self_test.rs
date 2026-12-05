//! Self-test against the factory trim.
//!
//! In self-test, the device moves the proof masses of the selected axes electrically. The
//! *self-test response* is the output with self-test on minus the output with self-test off.
//! The factory stored a trim code per axis in `SELF_TEST_X` to `SELF_TEST_A`; the register
//! map gives the formulas that turn the codes into the expected response (FT). An axis passes
//! when its response is within a tolerance of FT. The product specification sets the
//! tolerance to ±14 %.
//!
//! The formulas assume ±250 °/s and ±8 g, so the driver measures at these ranges and
//! restores the configuration afterwards. `core` has no `powf`, so the trims come from
//! tables of the 31 valid codes. A unit test checks the tables against the formulas.

use mpu6050_registers::{SelfTestA, SelfTestX, SelfTestY, SelfTestZ};

/// Time for the outputs to settle after the self-test bits change, in milliseconds.
pub(crate) const SETTLE_MS: u32 = 50;

/// Samples that each measurement averages.
pub(crate) const SAMPLES: u8 = 10;

/// Time between two samples of a measurement, in milliseconds. The self-test runs at 1 kHz.
pub(crate) const SAMPLE_INTERVAL_MS: u32 = 2;

/// The tolerance of the product specification for the change from the factory trim, in
/// percent.
pub const SELF_TEST_TOLERANCE_PERCENT: f32 = 14.0;

/// The result of [`Mpu6050::self_test`](crate::Mpu6050::self_test): the change of the
/// response from the factory trim, per axis in X, Y, Z order.
///
/// A change is `None` if the trim code is 0: the device has no factory trim for the axis
/// then, and the axis cannot pass.
#[derive(Debug, Default, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct SelfTestReport {
    /// Change of the gyroscope response from the factory trim, in percent.
    pub gyro_change_percent: [Option<f32>; 3],
    /// Change of the accelerometer response from the factory trim, in percent.
    pub accel_change_percent: [Option<f32>; 3],
}

impl SelfTestReport {
    /// Returns `true` if every axis has a factory trim and a change within
    /// `±tolerance_percent`. Use [`SELF_TEST_TOLERANCE_PERCENT`] for the datasheet limit.
    #[must_use]
    pub fn passed(&self, tolerance_percent: f32) -> bool {
        self.gyro_change_percent
            .iter()
            .chain(&self.accel_change_percent)
            .all(|change| change.is_some_and(|change| change.abs() <= tolerance_percent))
    }
}

/// The factory trim codes of all axes, each 0 to 31. 0 means no trim.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub(crate) struct TrimCodes {
    /// Gyroscope codes, X, Y, Z.
    pub(crate) gyro: [u8; 3],
    /// Accelerometer codes, X, Y, Z.
    pub(crate) accel: [u8; 3],
}

impl TrimCodes {
    /// Decodes `SELF_TEST_X`, `SELF_TEST_Y`, `SELF_TEST_Z` and `SELF_TEST_A`. The
    /// accelerometer codes have their upper three bits in the axis register and their lower
    /// two bits in `SELF_TEST_A`.
    pub(crate) fn from_registers([x, y, z, a]: [u8; 4]) -> Self {
        let (x, y, z, a) = (
            SelfTestX::from(x),
            SelfTestY::from(y),
            SelfTestZ::from(z),
            SelfTestA::from(a),
        );
        let accel = |high: u8, low: u8| high.wrapping_shl(2) | low;

        Self {
            gyro: [x.xg_test(), y.yg_test(), z.zg_test()],
            accel: [
                accel(x.xa_test_high(), a.xa_test_low()),
                accel(y.ya_test_high(), a.ya_test_low()),
                accel(z.za_test_high(), a.za_test_low()),
            ],
        }
    }

    /// Builds the report from the measured responses, in LSB at ±250 °/s and ±8 g.
    pub(crate) fn report(
        self,
        gyro_response: [f32; 3],
        accel_response: [f32; 3],
    ) -> SelfTestReport {
        let [gx, gy, gz] = self.gyro;
        let [ax, ay, az] = self.accel;
        let [rgx, rgy, rgz] = gyro_response;
        let [rax, ray, raz] = accel_response;
        // The register map gives the Y gyroscope trim a negative sign.
        let negative = |trim: Option<f32>| trim.map(|trim| -trim);

        SelfTestReport {
            gyro_change_percent: [
                change_percent(rgx, trim(&GYRO_TRIM_LSB, gx)),
                change_percent(rgy, negative(trim(&GYRO_TRIM_LSB, gy))),
                change_percent(rgz, trim(&GYRO_TRIM_LSB, gz)),
            ],
            accel_change_percent: [
                change_percent(rax, trim(&ACCEL_TRIM_LSB, ax)),
                change_percent(ray, trim(&ACCEL_TRIM_LSB, ay)),
                change_percent(raz, trim(&ACCEL_TRIM_LSB, az)),
            ],
        }
    }
}

/// Running sums of the outputs of one measurement, in LSB.
#[derive(Debug, Default, Copy, Clone)]
pub(crate) struct Sums {
    /// Gyroscope X, Y, Z.
    gyro: [f32; 3],
    /// Accelerometer X, Y, Z.
    accel: [f32; 3],
}

impl Sums {
    /// Adds the outputs of one sample.
    pub(crate) fn add(&mut self, raw: &crate::RawSample) {
        for (sum, value) in self.gyro.iter_mut().zip(raw.gyro) {
            *sum += f32::from(value);
        }

        for (sum, value) in self.accel.iter_mut().zip(raw.accel) {
            *sum += f32::from(value);
        }
    }

    /// Returns the self-test responses: the averages of `self` (self-test on) minus the
    /// averages of `off` (self-test off), gyroscope then accelerometer.
    pub(crate) fn response_over(self, off: Self) -> ([f32; 3], [f32; 3]) {
        let count = f32::from(SAMPLES);
        let difference = |on: [f32; 3], off: [f32; 3]| {
            let [x, y, z] = on;
            let [ox, oy, oz] = off;
            [(x - ox) / count, (y - oy) / count, (z - oz) / count]
        };

        (
            difference(self.gyro, off.gyro),
            difference(self.accel, off.accel),
        )
    }
}

/// Returns the factory trim of a code, or `None` for code 0 and invalid codes.
pub(crate) fn trim(table: &[f32; 31], code: u8) -> Option<f32> {
    let index = usize::from(code).checked_sub(1)?;

    table.get(index).copied()
}

/// Returns `(response − trim) / trim` in percent, or `None` without a trim.
fn change_percent(response: f32, trim: Option<f32>) -> Option<f32> {
    let trim = trim?;

    Some((response - trim) / trim * 100.0)
}

/// `25 · 131 · 1.046^(n − 1)` for codes `n` 1 to 31: the gyroscope factory trim, in LSB at ±250 °/s.
pub(crate) const GYRO_TRIM_LSB: [f32; 31] = [
    3275.0, 3425.65, 3583.23, 3748.0586, 3920.4692, 4100.8105, 4289.448, 4486.7627, 4693.154,
    4909.0386, 5134.8545, 5371.058, 5618.1265, 5876.5605, 6146.8823, 6429.6387, 6725.4023,
    7034.7705, 7358.37, 7696.855, 8050.9106, 8421.252, 8808.63, 9213.827, 9637.663, 10080.995,
    10544.722, 11029.778, 11537.148, 12067.857, 12622.979,
];

/// `4096 · 0.34 · (0.92 / 0.34)^((n − 1) / 30)` for codes `n` 1 to 31: the accelerometer
/// factory trim, in LSB at ±8 g.
pub(crate) const ACCEL_TRIM_LSB: [f32; 31] = [
    1392.64, 1439.6243, 1488.1937, 1538.4017, 1590.3036, 1643.9567, 1699.4197, 1756.754, 1816.0226,
    1877.2908, 1940.626, 2006.0979, 2073.7788, 2143.743, 2216.0676, 2290.8325, 2368.1196,
    2448.0142, 2530.604, 2615.9805, 2704.2373, 2795.4717, 2889.7842, 2987.2783, 3088.0618,
    3192.2456, 3299.944, 3411.2761, 3526.3643, 3645.3352, 3768.32,
];

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// For every register value and every response that averages of i16 outputs can
        /// give, each change is finite, and the verdict matches the changes.
        #[test]
        fn report_is_finite_and_consistent(
            registers in any::<[u8; 4]>(),
            gyro in any::<[i16; 3]>(),
            accel in any::<[i16; 3]>(),
            tolerance in 0.0_f32..100.0,
        ) {
            let codes = TrimCodes::from_registers(registers);
            let report = codes.report(gyro.map(f32::from), accel.map(f32::from));
            let changes = report.gyro_change_percent.iter().chain(&report.accel_change_percent);

            for change in changes.clone().flatten() {
                prop_assert!(change.is_finite());
            }

            let expected = changes.clone().all(|c| c.is_some_and(|c| c.abs() <= tolerance));
            prop_assert_eq!(report.passed(tolerance), expected);
        }
    }

    /// Checks every table entry against the register map formula, within f32 precision.
    #[test]
    fn tables_match_the_formulas() {
        /// The largest relative error of a table entry: about 8 f32 epsilons.
        const TOLERANCE: f64 = 1e-6;

        for (code, (&gyro, &accel)) in (1_u8..).zip(GYRO_TRIM_LSB.iter().zip(&ACCEL_TRIM_LSB)) {
            let exponent = f64::from(code) - 1.0_f64;
            let expected_gyro: f64 = 25.0 * 131.0 * 1.046_f64.powf(exponent);
            let expected_accel: f64 = 4096.0 * 0.34 * (0.92_f64 / 0.34).powf(exponent / 30.0);

            assert!(
                (f64::from(gyro) / expected_gyro - 1.0).abs() < TOLERANCE,
                "gyro code {code}"
            );
            assert!(
                (f64::from(accel) / expected_accel - 1.0).abs() < TOLERANCE,
                "accel code {code}"
            );
        }
    }

    /// Checks the split accelerometer codes and the gyroscope codes.
    #[test]
    fn trim_codes_combine_both_registers() {
        // X: XG 1, XA high 0b111; Y: YG 31, YA high 0; Z: ZG 0, ZA high 0b001. A: XA low 0b11,
        // YA low 0b01, ZA low 0b10.
        let codes =
            TrimCodes::from_registers([0b111_00001, 0b000_11111, 0b001_00000, 0b00_11_01_10]);

        assert_eq!(codes.gyro, [1, 31, 0]);
        assert_eq!(codes.accel, [0b11111, 0b00001, 0b00110]);
    }

    /// Checks that a response equal to the trim passes, with the negative Y gyroscope trim,
    /// and that a missing trim fails.
    #[test]
    fn report_compares_with_the_trim() {
        let codes = TrimCodes {
            gyro: [1; 3],
            accel: [1; 3],
        };

        let report = codes.report([3275.0, -3275.0, 3275.0], [1392.64; 3]);
        assert_eq!(report.gyro_change_percent, [Some(0.0); 3]);
        assert!(report.passed(SELF_TEST_TOLERANCE_PERCENT));

        let report = codes.report([3275.0, 3275.0, 3275.0], [1392.64; 3]);
        assert_eq!(
            report.gyro_change_percent[1],
            Some(-200.0),
            "wrong sign on Y"
        );
        assert!(!report.passed(SELF_TEST_TOLERANCE_PERCENT));

        let untrimmed = TrimCodes {
            gyro: [0, 1, 1],
            accel: [1; 3],
        };
        assert!(!untrimmed.report([0.0; 3], [0.0; 3]).passed(100.0));
    }
}
