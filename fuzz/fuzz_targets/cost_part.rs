#![no_main]

use aws_inventory::cost_command::read_part;
use libfuzzer_sys::fuzz_target;
use std::sync::Once;

static QUIET: Once = Once::new();

fuzz_target!(|data: &[u8]| {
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
