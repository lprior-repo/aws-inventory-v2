#![no_main]

use aws_inventory::cost_command::read_part;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut budget = aws_inventory::cost_command::budget::ExportBudget::new();
    if let Ok(rows) = read_part(
        bytes::Bytes::copy_from_slice(data),
        "part",
        "2026-01",
        &mut budget,
    ) {
        assert_eq!(rows.len(), budget.rows_read());
        for (index, row) in rows.iter().enumerate() {
            assert_eq!(row.row_number, index + 1);
            if let Some(start) = &row.period_start {
                assert!(start.starts_with("2026-01"));
            }
        }
    }
});
