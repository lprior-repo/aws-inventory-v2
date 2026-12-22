//! Pure conversions of CUR 2.0 Parquet values into the decimal and timestamp
//! text that `Cur2ExportRow` takes (`Conv` in specs/tla/cost_command).
//!
//! This module uses only `core` and `alloc` so the Kani harnesses and fuzz
//! targets can check it on its own.

use std::fmt::Write as _;

/// Fractional digits kept (`MONEY_SCALE` in `prices::p01`).
pub const MONEY_SCALE: usize = 10;
/// Largest |cost| of one line in units of 10^-MONEY_SCALE: 10^15 currency units.
///
/// `MAX_BILL_LINES * MAX_LINE_UNITS` = 10^30 < `i128::MAX`, so no bucket sum
/// can overflow (`OverflowUnreachable`).
pub const MAX_LINE_UNITS: u128 = 10_000_000_000_000_000_000_000_000;

/// Decimal text with at most `MONEY_SCALE` fractional digits, no exponent and
/// no negative zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    pub text: String,
    /// The shortest decimal had more than `MONEY_SCALE` fractional digits.
    pub rounded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConvError {
    Nonfinite,
    OutOfRange,
}

/// `Conv` without the line bound: NaN and infinity are refused; any finite
/// double becomes its shortest round-trip decimal rounded half to even at the
/// tenth fractional digit.
pub fn double_to_decimal(value: f64) -> Result<Decimal, ConvError> {
    if !value.is_finite() {
        return Err(ConvError::Nonfinite);
    }
    // `{}` prints the shortest decimal that round-trips and never an exponent.
    Ok(round_shortest(&format!("{value}")))
}

/// `Conv` for a cost: `double_to_decimal`, then |value| <= `MAX_LINE_UNITS`.
pub fn cost_to_decimal(value: f64) -> Result<Decimal, ConvError> {
    let decimal = double_to_decimal(value)?;
    if exceeds_line_bound(&decimal.text) {
        return Err(ConvError::OutOfRange);
    }
    Ok(decimal)
}

/// Rounds a plain decimal (`-?digits(.digits)?`) half to even at the tenth
/// fractional digit, as a string operation on its digits.
pub fn round_shortest(text: &str) -> Decimal {
    let (negative, body) = match text.strip_prefix('-') {
        Some(body) => (true, body),
        None => (false, text),
    };
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if frac.len() <= MONEY_SCALE {
        return canonical(negative, int.as_bytes(), frac.as_bytes(), false);
    }
    let (kept, dropped) = frac.as_bytes().split_at(MONEY_SCALE);
    let mut digits = Vec::with_capacity(int.len().saturating_add(MONEY_SCALE).saturating_add(1));
    digits.extend_from_slice(int.as_bytes());
    digits.extend_from_slice(kept);
    let mut rest = dropped.iter();
    let first = rest.next().copied().unwrap_or(b'0');
    let beyond_half = rest.any(|digit| *digit != b'0');
    let odd = kept.last().is_some_and(|digit| digit & 1 == 1);
    if first > b'5' || (first == b'5' && (beyond_half || odd)) {
        increment(&mut digits);
    }
    let (int, frac) = digits.split_at(digits.len().saturating_sub(MONEY_SCALE));
    canonical(negative, int, frac, true)
}

/// Adds one unit in the last place to a string of ASCII digits.
fn increment(digits: &mut Vec<u8>) {
    for digit in digits.iter_mut().rev() {
        if *digit == b'9' {
            *digit = b'0';
        } else {
            *digit = digit.saturating_add(1);
            return;
        }
    }
    digits.insert(0, b'1');
}

fn canonical(negative: bool, int: &[u8], frac: &[u8], rounded: bool) -> Decimal {
    let int = match int.iter().position(|digit| *digit != b'0') {
        Some(start) => int.get(start..).unwrap_or_default(),
        None => b"0",
    };
    let frac = match frac.iter().rposition(|digit| *digit != b'0') {
        Some(end) => frac.get(..=end).unwrap_or_default(),
        None => b"",
    };
    let zero = int == b"0" && frac.is_empty();
    let mut text = String::with_capacity(int.len().saturating_add(frac.len()).saturating_add(2));
    if negative && !zero {
        text.push('-');
    }
    text.push_str(&String::from_utf8_lossy(int));
    if !frac.is_empty() {
        text.push('.');
        text.push_str(&String::from_utf8_lossy(frac));
    }
    Decimal { text, rounded }
}

/// |text| scaled by 10^MONEY_SCALE is above `MAX_LINE_UNITS`.
pub fn exceeds_line_bound(text: &str) -> bool {
    match scaled_magnitude(text) {
        Some(units) => units > MAX_LINE_UNITS,
        None => true,
    }
}

/// |text| in units of 10^-MONEY_SCALE, or `None` when it has more than
/// `MONEY_SCALE` fractional digits or does not fit in `u128`.
pub fn scaled_magnitude(text: &str) -> Option<u128> {
    let body = text.strip_prefix('-').unwrap_or(text);
    let (int, frac) = body.split_once('.').unwrap_or((body, ""));
    if frac.len() > MONEY_SCALE {
        return None;
    }
    let mut units = digits_value(int)?;
    for _ in 0..MONEY_SCALE {
        units = units.checked_mul(10)?;
    }
    let mut fraction = digits_value(frac)?;
    for _ in frac.len()..MONEY_SCALE {
        fraction = fraction.checked_mul(10)?;
    }
    units.checked_add(fraction)
}

fn digits_value(digits: &str) -> Option<u128> {
    digits.bytes().try_fold(0u128, |value, digit| {
        if !digit.is_ascii_digit() {
            return None;
        }
        value
            .checked_mul(10)?
            .checked_add(u128::from(digit.wrapping_sub(b'0')))
    })
}

/// Unit of an INT64 Parquet `TIMESTAMP` column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeUnit {
    Millis,
    Micros,
}

impl TimeUnit {
    const fn per_second(self) -> i64 {
        match self {
            Self::Millis => 1_000,
            Self::Micros => 1_000_000,
        }
    }

    const fn digits(self) -> usize {
        match self {
            Self::Millis => 3,
            Self::Micros => 6,
        }
    }
}

/// `YYYY-MM-DDTHH:MM:SS[.fraction]Z` for a UTC instant, with the exact
/// fraction for the unit and none when it is zero. Years outside 0..=9999 are
/// written with their sign and digits, which the library rejects.
pub fn timestamp_text(value: i64, unit: TimeUnit) -> Option<String> {
    let per_second = unit.per_second();
    let seconds = value.checked_div_euclid(per_second)?;
    let fraction = value.checked_rem_euclid(per_second)?;
    let days = seconds.checked_div_euclid(86_400)?;
    let of_day = seconds.checked_rem_euclid(86_400)?;
    let (year, month, day) = civil_from_days(days)?;
    let hour = of_day.checked_div(3_600)?;
    let minute = of_day.checked_rem(3_600)?.checked_div(60)?;
    let second = of_day.checked_rem(60)?;
    let mut text = String::with_capacity(32);
    write!(
        text,
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}"
    )
    .ok()?;
    if fraction != 0 {
        write!(text, ".{fraction:0width$}", width = unit.digits()).ok()?;
    }
    text.push('Z');
    Some(text)
}

/// Proleptic Gregorian (year, month, day) of a day count from 1970-01-01
/// (H. Hinnant's `civil_from_days`).
pub fn civil_from_days(days: i64) -> Option<(i64, i64, i64)> {
    let shifted = days.checked_add(719_468)?;
    let era = shifted.checked_div_euclid(146_097)?;
    let day_of_era = shifted.checked_sub(era.checked_mul(146_097)?)?;
    let year_of_era = day_of_era
        .checked_sub(day_of_era.checked_div(1_460)?)?
        .checked_add(day_of_era.checked_div(36_524)?)?
        .checked_sub(day_of_era.checked_div(146_096)?)?
        .checked_div(365)?;
    let day_of_year = day_of_era.checked_sub(
        year_of_era
            .checked_mul(365)?
            .checked_add(year_of_era.checked_div(4)?)?
            .checked_sub(year_of_era.checked_div(100)?)?,
    )?;
    let shifted_month = day_of_year
        .checked_mul(5)?
        .checked_add(2)?
        .checked_div(153)?;
    let day = day_of_year
        .checked_sub(
            shifted_month
                .checked_mul(153)?
                .checked_add(2)?
                .checked_div(5)?,
        )?
        .checked_add(1)?;
    let month = if shifted_month < 10 {
        shifted_month.checked_add(3)?
    } else {
        shifted_month.checked_sub(9)?
    };
    let year = year_of_era
        .checked_add(era.checked_mul(400)?)?
        .checked_add(i64::from(month <= 2))?;
    Some((year, month, day))
}

#[cfg(kani)]
mod verification {
    use super::{MAX_LINE_UNITS, MONEY_SCALE, civil_from_days, round_shortest, scaled_magnitude};

    const INT_DIGITS: usize = 2;
    const FRAC_DIGITS: usize = 12;

    fn pow10(exponent: usize) -> u64 {
        let mut value = 1u64;
        let mut i = 0;
        while i < exponent {
            value = value.wrapping_mul(10);
            i = i.wrapping_add(1);
        }
        value
    }

    /// The spec's `RoundHalfEven(u, f, 10)` on magnitudes.
    fn spec_round(units: u64, frac_len: usize) -> u64 {
        if frac_len <= MONEY_SCALE {
            return units.wrapping_mul(pow10(MONEY_SCALE.wrapping_sub(frac_len)));
        }
        let divisor = pow10(frac_len.wrapping_sub(MONEY_SCALE));
        let quotient = units / divisor;
        let remainder = units % divisor;
        let twice = remainder.wrapping_mul(2);
        if twice > divisor || (twice == divisor && quotient % 2 == 1) {
            quotient.wrapping_add(1)
        } else {
            quotient
        }
    }

    /// Every decimal of up to 2 integer and 12 fractional digits rounds to
    /// the spec's half-to-even value, with no exponent, at most 10 fractional
    /// digits and no negative zero; the rounded flag is exactly "more than
    /// 10 fractional digits".
    #[kani::proof]
    #[kani::unwind(17)]
    fn rounding_matches_round_half_even() {
        let negative: bool = kani::any();
        let int_len: usize = kani::any();
        let frac_len: usize = kani::any();
        kani::assume((1..=INT_DIGITS).contains(&int_len));
        kani::assume(frac_len <= FRAC_DIGITS);
        let digits: [u8; INT_DIGITS + FRAC_DIGITS] = kani::any();
        let mut text = String::new();
        if negative {
            text.push('-');
        }
        let mut units = 0u64;
        let mut i = 0;
        while i < int_len.wrapping_add(frac_len) {
            let digit = digits[i] % 10;
            if i == int_len {
                text.push('.');
            }
            text.push(char::from(b'0'.wrapping_add(digit)));
            units = units.wrapping_mul(10).wrapping_add(u64::from(digit));
            i = i.wrapping_add(1);
        }
        let result = round_shortest(&text);
        let expected = spec_round(units, frac_len);
        let (body, sign) = match result.text.strip_prefix('-') {
            Some(body) => (body, true),
            None => (result.text.as_str(), false),
        };
        assert!(!result.text.contains('e') && !result.text.contains('E'));
        let frac = body.split_once('.').map_or("", |(_, frac)| frac);
        assert!(frac.len() <= MONEY_SCALE);
        assert!(scaled_magnitude(&result.text) == Some(u128::from(expected)));
        assert!(sign == (negative && expected != 0));
        assert!(result.rounded == (frac_len > MONEY_SCALE));
        kani::cover!(
            frac_len == 11 && digits[INT_DIGITS + 10] % 10 == 5,
            "a tie or near tie"
        );
    }

    /// The per-line bound sits exactly at 10^15 currency units.
    #[kani::proof]
    fn line_bound_constant_is_ten_to_the_twenty_five() {
        assert!(MAX_LINE_UNITS == 10u128.pow(25));
        assert!(scaled_magnitude("1000000000000000") == Some(MAX_LINE_UNITS));
    }

    /// Every day count an INT64 millisecond timestamp can reach converts
    /// without overflow to a valid month and day.
    #[kani::proof]
    fn civil_dates_are_total_on_timestamp_days() {
        let days: i64 = kani::any();
        kani::assume((-106_751_991_168..=106_751_991_167).contains(&days));
        let converted = civil_from_days(days);
        assert!(converted.is_some());
        if let Some((_, month, day)) = converted {
            assert!((1..=12).contains(&month));
            assert!((1..=31).contains(&day));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn text(value: f64) -> Result<(String, bool), ConvError> {
        double_to_decimal(value).map(|decimal| (decimal.text, decimal.rounded))
    }

    #[test]
    fn short_doubles_keep_their_shortest_decimal() {
        assert_eq!(text(0.1), Ok(("0.1".to_owned(), false)));
        assert_eq!(text(1.0), Ok(("1".to_owned(), false)));
        assert_eq!(text(-12.34), Ok(("-12.34".to_owned(), false)));
        assert_eq!(text(0.0000000001), Ok(("0.0000000001".to_owned(), false)));
        assert_eq!(text(123_456.789), Ok(("123456.789".to_owned(), false)));
    }

    #[test]
    fn negative_zero_and_values_that_round_to_zero_have_no_sign() {
        assert_eq!(text(-0.0), Ok(("0".to_owned(), false)));
        assert_eq!(text(0.0), Ok(("0".to_owned(), false)));
        assert_eq!(text(-1e-11), Ok(("0".to_owned(), true)));
        assert_eq!(text(-4e-11), Ok(("0".to_owned(), true)));
        assert_eq!(text(f64::from_bits(1)), Ok(("0".to_owned(), true)));
        assert_eq!(text(-f64::MIN_POSITIVE), Ok(("0".to_owned(), true)));
    }

    #[test]
    fn nan_and_infinities_are_refused() {
        for value in [f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(double_to_decimal(value), Err(ConvError::Nonfinite));
            assert_eq!(cost_to_decimal(value), Err(ConvError::Nonfinite));
        }
    }

    #[test]
    fn ties_at_the_tenth_digit_round_to_even_on_the_decimal_string() {
        assert_eq!(round_shortest("0.00000000005").text, "0");
        assert_eq!(round_shortest("0.00000000015").text, "0.0000000002");
        assert_eq!(round_shortest("0.00000000025").text, "0.0000000002");
        assert_eq!(round_shortest("-0.00000000035").text, "-0.0000000004");
        assert_eq!(round_shortest("-0.00000000005").text, "0");
        assert_eq!(round_shortest("2.50000000005").text, "2.5");
        assert_eq!(round_shortest("2.50000000015").text, "2.5000000002");
        // Beyond the half rounds up, below it rounds down.
        assert_eq!(round_shortest("0.000000000051").text, "0.0000000001");
        assert_eq!(round_shortest("0.000000000049").text, "0");
        // Doubles whose shortest decimal is a tie: the rule reads the
        // decimal string, so the result does not depend on whether the
        // binary value lies just above or below the tie.
        assert_eq!(text(1.5e-10), Ok(("0.0000000002".to_owned(), true)));
        assert_eq!(text(2.5e-10), Ok(("0.0000000002".to_owned(), true)));
        assert_eq!(text(-3.5e-10), Ok(("-0.0000000004".to_owned(), true)));
        assert_eq!(text(5e-11), Ok(("0".to_owned(), true)));
        // `{:.10}` rounds the binary value instead and disagrees on some ties.
        let disagreements = (1..2_000)
            .map(|k| f64::from(k) * 1e-10 + 5e-11)
            .filter(|value| {
                text(*value).map(|(text, _)| text)
                    != Ok(format!("{value:.10}")
                        .trim_end_matches('0')
                        .trim_end_matches('.')
                        .to_owned())
            })
            .count();
        assert!(disagreements > 0);
    }

    #[test]
    fn rounding_carries_into_the_integer_part() {
        assert_eq!(round_shortest("9.99999999995").text, "10");
        assert_eq!(round_shortest("0.99999999999").text, "1");
        assert_eq!(round_shortest("-99.999999999999").text, "-100");
        assert_eq!(round_shortest("0.00000000009").text, "0.0000000001");
    }

    #[test]
    fn usage_in_gigabytes_is_rounded_and_flagged() {
        let decimal = double_to_decimal(0.000_000_953_674_316_406_25);
        assert_eq!(
            decimal,
            Ok(Decimal {
                text: "0.0000009537".to_owned(),
                rounded: true
            })
        );
    }

    #[test]
    fn the_line_bound_is_ten_to_the_fifteen_currency_units() {
        assert_eq!(
            cost_to_decimal(1e15).map(|d| d.text),
            Ok("1000000000000000".to_owned())
        );
        assert_eq!(
            cost_to_decimal(-1e15).map(|d| d.text),
            Ok("-1000000000000000".to_owned())
        );
        assert_eq!(cost_to_decimal(1e15 + 0.125), Err(ConvError::OutOfRange));
        assert_eq!(cost_to_decimal(-1e16), Err(ConvError::OutOfRange));
        assert_eq!(cost_to_decimal(f64::MAX), Err(ConvError::OutOfRange));
        assert_eq!(cost_to_decimal(f64::MIN), Err(ConvError::OutOfRange));
        let huge = double_to_decimal(1e300).map(|d| d.text).unwrap_or_default();
        assert_eq!(huge.len(), 301);
        assert!(!huge.contains('e'));
        assert!(exceeds_line_bound("1000000000000000.0000000001"));
        assert!(!exceeds_line_bound("999999999999999.9999999999"));
        assert!(exceeds_line_bound("12x"));
    }

    #[test]
    fn scaled_magnitude_reads_plain_decimals_only() {
        assert_eq!(scaled_magnitude("-1.5"), Some(15_000_000_000));
        assert_eq!(scaled_magnitude("0"), Some(0));
        assert_eq!(scaled_magnitude("0.00000000001"), None);
        assert_eq!(scaled_magnitude("1.a"), None);
        assert_eq!(scaled_magnitude(&"9".repeat(40)), None);
    }

    #[test]
    fn timestamps_are_utc_text_with_the_exact_fraction() {
        let at = |value, unit| timestamp_text(value, unit).unwrap_or_default();
        assert_eq!(at(0, TimeUnit::Millis), "1970-01-01T00:00:00Z");
        assert_eq!(
            at(1_767_225_600_000, TimeUnit::Millis),
            "2026-01-01T00:00:00Z"
        );
        assert_eq!(
            at(1_767_225_600_500, TimeUnit::Millis),
            "2026-01-01T00:00:00.500Z"
        );
        assert_eq!(
            at(1_767_225_600_000_001, TimeUnit::Micros),
            "2026-01-01T00:00:00.000001Z"
        );
        assert_eq!(at(-1, TimeUnit::Millis), "1969-12-31T23:59:59.999Z");
        assert_eq!(
            at(1_709_164_800_000, TimeUnit::Millis),
            "2024-02-29T00:00:00Z"
        );
        assert_eq!(
            at(253_402_300_799_000, TimeUnit::Millis),
            "9999-12-31T23:59:59Z"
        );
        assert!(at(i64::MIN, TimeUnit::Millis).starts_with('-'));
        assert!(at(i64::MAX, TimeUnit::Millis).starts_with("292278994-"));
        assert!(timestamp_text(i64::MIN, TimeUnit::Micros).is_some());
    }

    fn naive_civil(days: i64) -> (i64, i64, i64) {
        let leap = |year: i64| (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let (mut year, mut left) = (1970i64, days);
        loop {
            let length = if leap(year) { 366 } else { 365 };
            if left < 0 {
                year -= 1;
                left += if leap(year) { 366 } else { 365 };
            } else if left >= length {
                left -= length;
                year += 1;
            } else {
                break;
            }
        }
        let months = [
            31,
            if leap(year) { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        let mut month = 1;
        for length in months {
            if left < length {
                break;
            }
            left -= length;
            month += 1;
        }
        (year, month, left + 1)
    }

    /// Ceiling-free reference: the exact value of a plain decimal scaled by
    /// 10^scale, when it fits.
    fn scaled(text: &str, scale: usize) -> Option<i128> {
        let negative = text.starts_with('-');
        let body = text.trim_start_matches('-');
        let (int, frac) = body.split_once('.').unwrap_or((body, ""));
        if frac.len() > scale {
            return None;
        }
        let digits = format!("{int}{frac}{}", "0".repeat(scale - frac.len()));
        let value: i128 = digits.parse().ok()?;
        Some(if negative { -value } else { value })
    }

    proptest! {
        #[test]
        fn civil_dates_match_a_day_by_day_count(days in -800_000i64..800_000) {
            prop_assert_eq!(civil_from_days(days), Some(naive_civil(days)));
        }

        #[test]
        fn every_finite_double_rounds_half_to_even_from_its_shortest_decimal(bits in any::<u64>()) {
            let value = f64::from_bits(bits);
            prop_assume!(value.is_finite());
            let shortest = format!("{value}");
            let decimal = double_to_decimal(value).map_err(|_| TestCaseError::fail("finite"))?;
            prop_assert!(!decimal.text.contains(['e', 'E']));
            prop_assert!(decimal.text != "-0");
            let frac = decimal.text.split_once('.').map_or("", |(_, frac)| frac);
            prop_assert!(frac.len() <= MONEY_SCALE);
            prop_assert!(!frac.ends_with('0'));
            let shortest_frac = shortest.split_once('.').map_or(0, |(_, frac)| frac.len());
            prop_assert_eq!(decimal.rounded, shortest_frac > MONEY_SCALE);
            // Exact check where the shortest decimal fits in i128 digits.
            let scale = shortest_frac.max(MONEY_SCALE);
            let unit = u32::try_from(scale - MONEY_SCALE).ok().and_then(|power| 10i128.checked_pow(power));
            if let (Some(exact), Some(rounded), Some(unit)) = (scaled(&shortest, scale), scaled(&decimal.text, scale), unit) {
                let error = (exact - rounded).abs();
                prop_assert!(2 * error <= unit, "{shortest} -> {}", decimal.text);
                if 2 * error == unit {
                    let last = rounded / unit;
                    prop_assert_eq!(last % 2, 0, "tie must round to even: {} -> {}", shortest, decimal.text);
                }
            }
        }

        #[test]
        fn accepted_costs_respect_the_line_bound(value in -2e15f64..2e15) {
            match cost_to_decimal(value) {
                Ok(decimal) => prop_assert!(scaled_magnitude(&decimal.text).is_some_and(|units| units <= MAX_LINE_UNITS)),
                Err(error) => {
                    prop_assert_eq!(error, ConvError::OutOfRange);
                    prop_assert!(value.abs() > 1e15);
                }
            }
        }

        #[test]
        fn rounding_is_exact_on_generated_decimals(
            negative in any::<bool>(),
            int in "[0-9]{1,6}",
            frac in "[0-9]{0,18}",
        ) {
            let text = format!("{}{int}{}{frac}", if negative { "-" } else { "" }, if frac.is_empty() { "" } else { "." });
            let decimal = round_shortest(&text);
            let scale = frac.len().max(MONEY_SCALE);
            let exact = scaled(&text, scale).ok_or_else(|| TestCaseError::fail("fits"))?;
            let rounded = scaled(&decimal.text, scale).ok_or_else(|| TestCaseError::fail("fits"))?;
            let unit = 10i128.pow(u32::try_from(scale - MONEY_SCALE).unwrap_or(0));
            prop_assert_eq!(rounded % unit, 0);
            prop_assert!(2 * (exact - rounded).abs() <= unit);
            if 2 * (exact - rounded).abs() == unit {
                prop_assert_eq!((rounded / unit) % 2, 0);
            }
            prop_assert_eq!(decimal.rounded, frac.len() > MONEY_SCALE);
        }
    }
}
