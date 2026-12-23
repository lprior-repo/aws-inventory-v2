#![no_main]

//! Reading an arbitrary byte string as a CUR 2.0 Parquet part never panics:
//! it refuses, or projects rows numbered from 1 that belong to the period.

use aws_inventory::cost_command::read_part;
use libfuzzer_sys::fuzz_target;
use std::sync::Once;

static QUIET: Once = Once::new();

fuzz_target!(|data: &[u8]| {
    // `read_part` turns a Parquet reader panic into a refusal with
    // catch_unwind; libFuzzer's panic hook would abort first. A panic that
    // escapes `read_part` still aborts, because libfuzzer-sys catches it.
    QUIET.call_once(|| std::panic::set_hook(Box::new(|_| {})));
    let mut count = 0usize;
    if let Ok(rows) = read_part(
        bytes::Bytes::copy_from_slice(data),
        "part",
        "2026-01",
        &mut count,
    ) {
        assert_eq!(rows.len(), count);
        for (index, row) in rows.iter().enumerate() {
            assert_eq!(row.row_number, index + 1);
            if let Some(start) = &row.period_start {
                assert!(start.starts_with("2026-01"));
            }
        }
    }
});
