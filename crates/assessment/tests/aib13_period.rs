#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::finance::cur_line::{BillingPeriod, CurParseError};

#[test]
fn canonical_months_round_trip_without_aliases() -> Result<(), CurParseError> {
    for year in 1..=9999u16 {
        for month in 1..=12u8 {
            let raw = format!("{year:04}-{month:02}");
            let parsed = BillingPeriod::parse(&raw)?;
            assert_eq!(parsed.as_str(), raw);
            assert_eq!(parsed.year(), year);
            assert_eq!(parsed.month(), month);
        }
    }
    Ok(())
}

#[test]
fn malformed_nonempty_months_remain_invalid() {
    for raw in [
        "0000-01",
        "2026-00",
        "2026-13",
        "2026-99",
        "2026/01",
        "2026-1",
        "026-01",
        "02026-01",
        "2026-001",
        "2026-01 ",
        " 2026-01",
        "202x-01",
        "2026-0x",
        "２０２６-０１",
        "2026-\t1",
    ] {
        assert_eq!(
            BillingPeriod::parse(raw),
            Err(CurParseError::InvalidPeriod),
            "{raw:?}"
        );
    }
    assert!(matches!(
        BillingPeriod::parse(""),
        Err(CurParseError::EmptyField(_))
    ));
}
