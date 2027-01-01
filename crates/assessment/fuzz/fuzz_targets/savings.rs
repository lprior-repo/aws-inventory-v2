#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;
use std::str;

use inventory_assessment::report::csv::savings::{
    BillingPeriod, CurrencyCode, MAX_SAVINGS_AMOUNT_BYTES, SavingsAmount,
};

const MAX_SAVINGS_INPUT_BYTES: usize = MAX_SAVINGS_AMOUNT_BYTES * 2;

fn inspect(input: &[u8]) {
    let bounded = input
        .get(..MAX_SAVINGS_INPUT_BYTES)
        .map_or(input, |prefix| prefix);
    let Ok(value) = str::from_utf8(bounded) else {
        return;
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let valid_amount = value.len() <= MAX_SAVINGS_AMOUNT_BYTES
        && value
            .split_once('.')
            .map_or_else(|| digits(value), |(a, b)| digits(a) && digits(b));
    assert_eq!(SavingsAmount::new(value).is_ok(), valid_amount);
    assert_eq!(
        CurrencyCode::new(value).is_ok(),
        value.len() == 3 && value.bytes().all(|b| b.is_ascii_uppercase())
    );
    for (period, name) in [
        (BillingPeriod::Hourly, "hourly"),
        (BillingPeriod::Daily, "daily"),
        (BillingPeriod::Weekly, "weekly"),
        (BillingPeriod::Monthly, "monthly"),
        (BillingPeriod::Quarterly, "quarterly"),
        (BillingPeriod::Annual, "annual"),
    ] {
        assert_eq!(period.as_str(), name);
    }
    if let Ok(amount) = SavingsAmount::new(value) {
        let bytes = amount.as_str().as_bytes();
        assert!(!bytes.is_empty());
        assert!(bytes.len() <= MAX_SAVINGS_AMOUNT_BYTES);
        let mut saw_decimal = false;
        let mut saw_digit_before_decimal = false;
        let mut saw_digit_after_decimal = false;
        for byte in bytes {
            assert!(byte.is_ascii_digit() || *byte == b'.');
            if *byte == b'.' {
                assert!(!saw_decimal);
                saw_decimal = true;
            } else if saw_decimal {
                saw_digit_after_decimal = true;
            } else {
                saw_digit_before_decimal = true;
            }
        }
        if saw_decimal {
            assert!(saw_digit_before_decimal);
            assert!(saw_digit_after_decimal);
        }
    }
    if let Ok(currency) = CurrencyCode::new(value) {
        let code = currency.as_str();
        assert_eq!(code.len(), 3);
        assert!(code.bytes().all(|byte| byte.is_ascii_uppercase()));
    }
}

fuzz_target!(|input: &[u8]| {
    inspect(input);
});
