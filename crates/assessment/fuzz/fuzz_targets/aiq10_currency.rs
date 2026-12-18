#![no_main]
use inventory_assessment::query::q10::CurrencyCode;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let Ok(value) = <[u8; 3]>::try_from(bytes) {
        if let Ok(currency) = CurrencyCode::new(value) {
            assert_eq!(currency.as_bytes(), *b"USD");
            assert!(value.iter().all(u8::is_ascii_uppercase));
        }
    }
});
