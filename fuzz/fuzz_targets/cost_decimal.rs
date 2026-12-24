#![no_main]

//! Every double converts without panicking to decimal text with no exponent,
//! at most 10 fractional digits and no negative zero, within half a unit of
//! the tenth digit of its shortest decimal, ties to even; timestamps of any
//! INT64 value convert without panicking.

use aws_inventory::cost_command::convert::{
    ConvError, MAX_LINE_UNITS, TimeUnit, cost_to_decimal, double_to_decimal, round_shortest,
    scaled_magnitude, timestamp_text,
};
use libfuzzer_sys::fuzz_target;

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

fn check_rounding(shortest: &str, text: &str) {
    assert!(!text.contains(['e', 'E']));
    assert_ne!(text, "-0");
    let frac = text.split_once('.').map_or("", |(_, frac)| frac);
    assert!(frac.len() <= 10);
    let shortest_frac = shortest.split_once('.').map_or(0, |(_, frac)| frac.len());
    let scale = shortest_frac.max(10);
    let unit = u32::try_from(scale - 10)
        .ok()
        .and_then(|power| 10i128.checked_pow(power));
    if let (Some(exact), Some(rounded), Some(unit)) =
        (scaled(shortest, scale), scaled(text, scale), unit)
    {
        let error = (exact - rounded).abs();
        assert!(2 * error <= unit, "{shortest} -> {text}");
        if 2 * error == unit {
            assert_eq!((rounded / unit) % 2, 0, "tie to even: {shortest} -> {text}");
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let mut bytes = [0u8; 8];
    for (slot, byte) in bytes.iter_mut().zip(data) {
        *slot = *byte;
    }
    let value = f64::from_bits(u64::from_le_bytes(bytes));
    match double_to_decimal(value) {
        Ok(decimal) => {
            let shortest = format!("{value}");
            check_rounding(&shortest, &decimal.text);
            match cost_to_decimal(value) {
                Ok(cost) => {
                    assert_eq!(cost, decimal);
                    assert!(
                        scaled_magnitude(&cost.text).is_some_and(|units| units <= MAX_LINE_UNITS)
                    );
                }
                Err(error) => {
                    assert_eq!(error, ConvError::OutOfRange);
                    assert!(value.abs() > 1e15);
                }
            }
        }
        Err(error) => {
            assert_eq!(error, ConvError::Nonfinite);
            assert!(!value.is_finite());
        }
    }
    let integer = i64::from_le_bytes(bytes);
    for unit in [TimeUnit::Millis, TimeUnit::Micros] {
        let text = timestamp_text(integer, unit).expect("every INT64 timestamp has a date");
        assert!(text.ends_with('Z'));
    }
    // Plain digit strings from the rest of the input.
    if let Some(rest) = data.get(8..) {
        let digits: String = rest
            .iter()
            .take(40)
            .map(|byte| char::from(b'0' + byte % 10))
            .collect();
        if !digits.is_empty() {
            let split = usize::from(data[0]) % digits.len();
            let (int, frac) = digits.split_at(split.max(1).min(digits.len()));
            let text = if frac.is_empty() {
                int.to_owned()
            } else {
                format!("{int}.{frac}")
            };
            let negative = data[1] & 1 == 1;
            let text = if negative { format!("-{text}") } else { text };
            check_rounding(&text, &round_shortest(&text).text);
        }
    }
});
