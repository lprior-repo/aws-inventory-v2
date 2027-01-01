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

use inventory_assessment::ops::quota_value::{
    QuotaCode, QuotaInputError, QuotaQuantity, QuotaSnapshotRecord, QuotaUnit, QuotaUsage,
    QuotaValue, parse_quota_value,
};
use inventory_core::inventory::{AccountId, Region};
use proptest::prelude::*;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn record<'a>(
    code: &'a str,
    account: &'a str,
    region: &'a str,
    limit: &'a str,
    usage: Option<&'a str>,
    unit: &'a str,
) -> QuotaSnapshotRecord<'a> {
    QuotaSnapshotRecord {
        code,
        account,
        region,
        limit,
        usage,
        unit,
    }
}

fn accepted<'a>(limit: &'a str, usage: Option<&'a str>) -> QuotaSnapshotRecord<'a> {
    record(
        "L-1",
        "123456789012",
        "us-west-2",
        limit,
        usage,
        "requests/second",
    )
}

#[test]
fn valid_snapshot_preserves_exact_limit_usage_and_identity() {
    let value =
        parse_quota_value(&accepted("100.25", Some("60.125"))).expect("valid quota snapshot");
    assert_eq!(
        value,
        QuotaValue {
            code: QuotaCode::parse("L-1").expect("literal code"),
            account: AccountId::parse("123456789012").expect("literal account"),
            region: Region::parse("us-west-2").expect("literal region"),
            limit: QuotaQuantity::parse("100.25").expect("literal limit"),
            usage: QuotaUsage::Known(QuotaQuantity::parse("60.125").expect("literal usage")),
            unit: QuotaUnit::parse("requests/second").expect("literal unit"),
        }
    );
    assert_eq!(value.limit.coefficient(), 10_025);
    assert_eq!(value.limit.scale(), 2);
    match value.usage {
        QuotaUsage::Known(quantity) => {
            assert_eq!(quantity.coefficient(), 60_125);
            assert_eq!(quantity.scale(), 3);
        }
        QuotaUsage::Unknown => assert!(false, "known usage expected"),
    }
}

#[test]
fn accepted_case_repeats_through_public_ops_boundary_with_identical_result() {
    let first = inventory_assessment::ops::quota_value::parse_quota_value(&accepted(
        "100.25",
        Some("60.125"),
    ));
    let second = inventory_assessment::ops::quota_value::parse_quota_value(&accepted(
        "100.25",
        Some("60.125"),
    ));
    assert!(first.is_ok());
    assert_eq!(second, first);
}

#[test]
fn negative_or_nonnumeric_value_after_success_is_rejected_without_stale_result() {
    let first = parse_quota_value(&accepted("100.25", Some("60.125")));
    assert!(first.is_ok());
    for bad in ["-1", "abc", "", ".5", "1.", "1.2.3", "+1", "1e3"] {
        assert_eq!(
            parse_quota_value(&accepted("100.25", Some(bad))),
            Err(QuotaInputError::InvalidQuantity),
            "usage {bad:?}"
        );
    }
    assert_eq!(
        parse_quota_value(&accepted("-0.1", Some("1"))),
        Err(QuotaInputError::InvalidQuantity)
    );
}

#[test]
fn absent_usage_is_unknown_and_keeps_known_limit() {
    let value = parse_quota_value(&accepted("100.25", None)).expect("valid partial snapshot");
    assert_eq!(value.usage, QuotaUsage::Unknown);
    assert_eq!(value.limit.coefficient(), 10_025);
    assert_eq!(value.limit.scale(), 2);
    assert_eq!(value.code.as_str(), "L-1");
    assert_eq!(value.account.as_str(), "123456789012");
    assert_eq!(value.unit.as_str(), "requests/second");
}

#[test]
fn decimal_bounds_and_malformed_shapes_are_enforced() {
    let thirty_eight_nines = "9".repeat(38);
    let max_digits =
        QuotaQuantity::parse(&thirty_eight_nines).expect("38 digits fit exact coefficient");
    assert_eq!(max_digits.coefficient().to_string(), thirty_eight_nines);
    assert_eq!(max_digits.scale(), 0);

    let max_scale = QuotaQuantity::parse("1.123456").expect("six fractional digits fit");
    assert_eq!(max_scale.coefficient(), 1_123_456);
    assert_eq!(max_scale.scale(), 6);
    assert_eq!(
        QuotaQuantity::parse(&"9".repeat(39)).err(),
        Some(QuotaInputError::InvalidQuantity)
    );

    for bad in [
        "1.1234567",
        "1000000000000000000000000000000000000000",
        "-1",
        " 1",
        "1 ",
        "1e2",
        "NaN",
        "",
    ] {
        assert_eq!(
            QuotaQuantity::parse(bad).err(),
            Some(QuotaInputError::InvalidQuantity),
            "quantity {bad:?}"
        );
    }

    let too_long = "1".repeat(129);
    assert_eq!(
        QuotaQuantity::parse(&too_long).err(),
        Some(QuotaInputError::InvalidQuantity)
    );
    let limit_128 = "1".repeat(128);
    assert_eq!(
        QuotaQuantity::parse(&limit_128).err(),
        Some(QuotaInputError::InvalidQuantity)
    );
}

#[test]
fn numerically_equal_quantities_share_equality_and_hash_while_keeping_scale() {
    let shorter = QuotaQuantity::parse("100.25").expect("short scale");
    let longer = QuotaQuantity::parse("100.250").expect("trailing zero");
    let whole = QuotaQuantity::parse("100").expect("integer");
    let padded = QuotaQuantity::parse("100.00").expect("padded integer");
    let distinct = QuotaQuantity::parse("100.251").expect("distinct value");

    assert_eq!(shorter, longer);
    assert_eq!(whole, padded);
    assert_ne!(shorter, distinct);
    assert_eq!(shorter.coefficient(), 10_025);
    assert_eq!(shorter.scale(), 2);
    assert_eq!(longer.coefficient(), 100_250);
    assert_eq!(longer.scale(), 3);
    assert_eq!(whole.scale(), 0);
    assert_eq!(padded.scale(), 2);

    let mut first = DefaultHasher::new();
    shorter.hash(&mut first);
    let mut second = DefaultHasher::new();
    longer.hash(&mut second);
    assert_eq!(first.finish(), second.finish());

    let zero = QuotaQuantity::parse("0").expect("zero");
    let scaled_zero = QuotaQuantity::parse("0.000").expect("scaled zero");
    assert_eq!(zero, scaled_zero);
    let mut third = DefaultHasher::new();
    zero.hash(&mut third);
    let mut fourth = DefaultHasher::new();
    scaled_zero.hash(&mut fourth);
    assert_eq!(third.finish(), fourth.finish());
    assert_eq!(scaled_zero.scale(), 3);
}

#[test]
fn global_scope_and_identity_errors_are_typed() {
    let global = parse_quota_value(&record(
        "L-1",
        "123456789012",
        "global",
        "100",
        Some("0"),
        "Count",
    ))
    .expect("global quota value");
    assert_eq!(global.region, Region::Global);
    assert_eq!(
        global.usage,
        QuotaUsage::Known(QuotaQuantity::parse("0").expect("zero"))
    );

    assert_eq!(
        parse_quota_value(&record("", "123456789012", "us-west-2", "1", None, "Count")),
        Err(QuotaInputError::InvalidCode)
    );
    assert_eq!(
        parse_quota_value(&record("L-1", "12345", "us-west-2", "1", None, "Count")),
        Err(QuotaInputError::InvalidAccount)
    );
    assert_eq!(
        parse_quota_value(&record("L-1", "123456789012", "bad", "1", None, "Count")),
        Err(QuotaInputError::InvalidRegion)
    );
    assert_eq!(
        parse_quota_value(&record("L-1", "123456789012", "us-west-2", "1", None, "")),
        Err(QuotaInputError::InvalidUnit)
    );
    assert_eq!(
        parse_quota_value(&record(
            "L-1",
            "123456789012",
            "us-west-2",
            "1.1234567",
            None,
            "Count",
        )),
        Err(QuotaInputError::InvalidQuantity)
    );
}

fn decimal_text() -> impl Strategy<Value = String> {
    (
        prop::collection::vec(prop::sample::select(vec!['0', '1', '2', '9']), 1..=10),
        0_usize..=6,
    )
        .prop_map(|(chars, scale)| {
            let digits: String = chars.into_iter().collect();
            if scale == 0 {
                digits
            } else {
                let split = digits.len().saturating_sub(scale).max(1);
                let (whole, fraction) = digits.split_at(split.min(digits.len()));
                format!("{whole}.{fraction}")
            }
        })
}

fn oracle(text: &str) -> Result<(u128, u8), QuotaInputError> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let digits = format!("{whole}{fraction}");
    if digits.is_empty()
        || digits.len() > 38
        || fraction.len() > 6
        || (text.contains('.') && fraction.is_empty())
    {
        return Err(QuotaInputError::InvalidQuantity);
    }
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(QuotaInputError::InvalidQuantity);
    }
    let coefficient = digits
        .parse::<u128>()
        .map_err(|_| QuotaInputError::InvalidQuantity)?;
    let scale = u8::try_from(fraction.len()).map_err(|_| QuotaInputError::InvalidQuantity)?;
    Ok((coefficient, scale))
}

proptest! {
    #![proptest_config(ProptestConfig { rng_seed: proptest::test_runner::RngSeed::Fixed(1601), ..ProptestConfig::default() })]
    #[test]
    fn decimal_parser_matches_independent_oracle(limit in decimal_text(), usage in prop::option::of(decimal_text())) {
        let expected_limit = oracle(&limit);
        let expected_usage = usage.as_deref().map(oracle).transpose();
        let parsed = parse_quota_value(&accepted(&limit, usage.as_deref()));
        match (expected_limit, expected_usage) {
            (Ok(resolved_limit), Ok(resolved_usage)) => {
                let value = parsed.map_err(|error| TestCaseError::fail(error.to_string()))?;
                prop_assert_eq!(value.code.as_str(), "L-1");
                prop_assert_eq!(value.account.as_str(), "123456789012");
                prop_assert_eq!(value.region.as_str(), "us-west-2");
                prop_assert_eq!(value.unit.as_str(), "requests/second");
                prop_assert_eq!((value.limit.coefficient(), value.limit.scale()), resolved_limit);
                let actual_usage = match value.usage {
                    QuotaUsage::Known(quantity) => Some((quantity.coefficient(), quantity.scale())),
                    QuotaUsage::Unknown => None,
                };
                prop_assert_eq!(actual_usage, resolved_usage);
            }
            _ => prop_assert_eq!(parsed, Err(QuotaInputError::InvalidQuantity)),
        }
    }
}
