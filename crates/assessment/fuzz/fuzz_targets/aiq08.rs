#![no_main]

use inventory_assessment::query::q08;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: &[u8]| {
    if let Ok(text) = std::str::from_utf8(input) {
        if let Ok(id) = q08::parse_query_id(text) {
            let canonical = id.to_string();
            assert_eq!(q08::parse_query_id(&canonical).map(|parsed| parsed.get()), Ok(id.get()));
        }
    }
});
