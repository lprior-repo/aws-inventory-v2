#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;

#[path = "report/lifecycle.rs"]
mod lifecycle;

fuzz_target!(|input: &[u8]| {
    lifecycle::inspect(input);
});
