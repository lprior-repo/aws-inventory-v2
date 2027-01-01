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

use inventory_assessment::ops::calendar::{LifecycleInputError, parse_date};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use proptest::prelude::*;
use std::error::Error;

fn row<'a>(version: &'a str, extended: Option<&'a str>) -> EksCalendarRow<'a> {
    EksCalendarRow {
        version,
        standard_support_end: "2031-04-05",
        extended_support_end: extended,
    }
}

fn minor_of(version: &str) -> Result<u16, LifecycleInputError> {
    parse_eks_milestone(&row(version, None)).map(|milestone| milestone.version().minor())
}

fn oracle_minor(version: &str) -> Result<u16, LifecycleInputError> {
    let rejected = Err(LifecycleInputError::InvalidEksVersion);
    let Some(minor) = version.strip_prefix("1.") else {
        return rejected;
    };
    let all_digits = !minor.is_empty() && minor.bytes().all(|byte| byte.is_ascii_digit());
    let no_leading_zero = minor == "0" || !minor.starts_with('0');
    match (all_digits, no_leading_zero, minor.parse::<u16>()) {
        (true, true, Ok(value)) => Ok(value),
        _ => rejected,
    }
}

fn version_text() -> impl Strategy<Value = String> {
    let prefix = prop::sample::select(vec!["", "1.", "2.", "01.", "1"]);
    let body = prop::collection::vec(
        prop::sample::select(vec!['0', '1', '2', '9', '5', '.', 'x', '-', '+', ' ']),
        0..7,
    );
    (prefix, body).prop_map(|(item_prefix, chars)| {
        let tail: String = chars.into_iter().collect();
        format!("{item_prefix}{tail}")
    })
}

#[test]
fn accepted_row_keeps_standard_and_extended_dates() -> Result<(), Box<dyn Error>> {
    let milestone = parse_eks_milestone(&row("1.99", Some("2031-10-05")))?;
    assert_eq!(milestone.version().minor(), 99);
    assert_eq!(milestone.standard_end().date(), &parse_date("2031-04-05")?);
    assert_eq!(
        milestone.extended_end().map(|end| end.date()),
        Some(&parse_date("2031-10-05")?)
    );
    Ok(())
}

#[test]
fn repeated_accepted_row_is_identical() -> Result<(), Box<dyn Error>> {
    let input = row("1.99", Some("2031-10-05"));
    assert_eq!(parse_eks_milestone(&input)?, parse_eks_milestone(&input)?);
    Ok(())
}

#[test]
fn invalid_row_after_success_is_rejected_exactly() -> Result<(), Box<dyn Error>> {
    assert_eq!(minor_of("1.99")?, 99);
    assert_eq!(minor_of("2.1"), Err(LifecycleInputError::InvalidEksVersion));
    assert_eq!(minor_of("1.98")?, 98);
    Ok(())
}

#[test]
fn standard_only_boundary_has_no_extended_end() -> Result<(), Box<dyn Error>> {
    let milestone = parse_eks_milestone(&row("1.0", None))?;
    assert_eq!(milestone.version().minor(), 0);
    assert!(milestone.extended_end().is_none());
    Ok(())
}

#[test]
fn version_rejection_set_is_exact() {
    for version in [
        "", "1.", "1", "1.x", "1.-1", "1.+1", "1. 1", "1.1a", "1.05", "01.1", "2.1", "1.65536",
        "1,1", " 1.1",
    ] {
        assert_eq!(
            minor_of(version),
            Err(LifecycleInputError::InvalidEksVersion),
            "version {version:?}"
        );
    }
}

#[test]
fn version_boundaries_are_exact() -> Result<(), Box<dyn Error>> {
    assert_eq!(minor_of("1.0")?, 0);
    assert_eq!(minor_of("1.65535")?, u16::MAX);
    assert_eq!(
        minor_of("1.65536"),
        Err(LifecycleInputError::InvalidEksVersion)
    );
    Ok(())
}

#[test]
fn malformed_standard_date_is_rejected_exactly() {
    let input = EksCalendarRow {
        version: "1.99",
        standard_support_end: "2031-02-30",
        extended_support_end: None,
    };
    assert_eq!(
        parse_eks_milestone(&input),
        Err(LifecycleInputError::InvalidDate)
    );
}

proptest! {
    #[test]
    fn canonical_minors_round_trip(minor in 0_u16..=u16::MAX) {
        prop_assert_eq!(minor_of(&format!("1.{minor}")), Ok(minor));
    }

    #[test]
    fn version_grammar_matches_oracle(text in version_text()) {
        prop_assert_eq!(minor_of(&text), oracle_minor(&text));
    }
}
