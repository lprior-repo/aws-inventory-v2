#![no_main]
use inventory_assessment::query::q10::BillingPeriod;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if bytes.len() <= 32 {
        if let Ok(value) = std::str::from_utf8(bytes) {
            if let Ok(period) = BillingPeriod::parse(value) {
                assert!((1970..=9999).contains(&period.year()));
                assert!((1..=12).contains(&period.month()));
            }
        }
    }
});
