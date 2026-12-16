use inventory_assessment::ops::quota_value::{
    QuotaCode, QuotaInputError, QuotaQuantity, QuotaSnapshotRecord, QuotaUnit, QuotaUsage,
    QuotaValue, parse_quota_value,
};
use inventory_core::inventory::{AccountId, Region};
use proptest::prelude::*;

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
fn repeated_parse_returns_the_same_observable_result() {
    let first = parse_quota_value(&accepted("100.25", Some("60.125")));
    let second = parse_quota_value(&accepted("100.25", Some("60.125")));
    assert_eq!(first, second);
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
    let max_digits = QuotaQuantity::parse("99999999999999999999999999999999999999")
        .expect("38 digits fit exact coefficient");
    assert_eq!(max_digits.coefficient(), u128::MAX);
    assert_eq!(max_digits.scale(), 0);

    let max_scale = QuotaQuantity::parse("1.123456").expect("six fractional digits fit");
    assert_eq!(max_scale.coefficient(), 1_123_456);
    assert_eq!(max_scale.scale(), 6);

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
        let expected_usage = usage.as_deref().map(oracle);
        let parsed = parse_quota_value(&accepted(&limit, usage.as_deref()));
        match (expected_limit, expected_usage) {
            (Ok((limit_coefficient, limit_scale)), Some(Ok((usage_coefficient, usage_scale)))) => {
                let expected = QuotaValue {
                    code: QuotaCode::parse("L-1").expect("literal code"),
                    account: AccountId::parse("123456789012").expect("literal account"),
                    region: Region::parse("us-west-2").expect("literal region"),
                    limit: QuotaQuantity::parse(&limit).expect("oracle accepted limit"),
                    usage: QuotaUsage::Known(QuotaQuantity::parse(usage.as_deref().unwrap_or("0")).expect("oracle accepted usage")),
                    unit: QuotaUnit::parse("requests/second").expect("literal unit"),
                };
                prop_assert_eq!(parsed, Ok(expected));
                if let Ok(value) = parsed {
                    prop_assert_eq!((value.limit.coefficient(), value.limit.scale()), (limit_coefficient, limit_scale));
                    if let QuotaUsage::Known(quantity) = value.usage {
                        prop_assert_eq!((quantity.coefficient(), quantity.scale()), (usage_coefficient, usage_scale));
                    }
                }
            }
            (Ok((limit_coefficient, limit_scale)), None) => {
                prop_assert_eq!(
                    parsed,
                    Ok(QuotaValue {
                        code: QuotaCode::parse("L-1").expect("literal code"),
                        account: AccountId::parse("123456789012").expect("literal account"),
                        region: Region::parse("us-west-2").expect("literal region"),
                        limit: QuotaQuantity::parse(&limit).expect("oracle accepted limit"),
                        usage: QuotaUsage::Unknown,
                        unit: QuotaUnit::parse("requests/second").expect("literal unit"),
                    })
                );
                if let Ok(value) = parsed {
                    prop_assert_eq!((value.limit.coefficient(), value.limit.scale()), (limit_coefficient, limit_scale));
                }
            }
            _ => prop_assert_eq!(parsed, Err(QuotaInputError::InvalidQuantity)),
        }
    }
}
