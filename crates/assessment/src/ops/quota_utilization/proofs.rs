use super::{QuotaUtilizationValue, assess_quota_utilization};
use crate::evidence::fact::CoverageClass;
use crate::ops::quota_value::{
    QuotaInputError, QuotaSnapshotRecord, QuotaUsage, parse_quota_value,
};

#[kani::proof]
fn production_classifier_covers_unknown_undefined_and_known_partition() {
    let usage_known: bool = kani::any();
    let limit: u128 = kani::any();
    let fresh: bool = kani::any();
    let decision = super::decision::classify(usage_known, limit, fresh);
    let expected = if !usage_known || !fresh {
        super::decision::Decision::Unknown
    } else if limit == 0 {
        super::decision::Decision::Undefined
    } else {
        super::decision::Decision::Known
    };
    assert_eq!(decision, expected);
    kani::cover!(
        !usage_known && fresh && limit == 0,
        "unknown usage at zero limit"
    );
    kani::cover!(
        usage_known && fresh && limit == 0,
        "known usage at zero limit"
    );
    kani::cover!(
        usage_known && fresh && limit > 0,
        "known usage at positive limit"
    );
    kani::cover!(
        usage_known && !fresh && limit == 0,
        "nonfresh coverage at zero limit"
    );
}

fn snapshot<'a>(limit: &'a str, usage: Option<&'a str>) -> QuotaSnapshotRecord<'a> {
    QuotaSnapshotRecord {
        code: "L-1",
        account: "123456789012",
        region: "global",
        limit,
        usage,
        unit: "requests/second",
    }
}

fn parse_case(
    limit: &str,
    usage: Option<&str>,
) -> Result<crate::ops::quota_value::QuotaValue, QuotaInputError> {
    parse_quota_value(&snapshot(limit, usage))
}

#[kani::proof]
#[kani::unwind(18)]
fn public_boundary_returns_the_exact_fresh_usage_to_limit_ratio() {
    let parsed = parse_case("100.25", Some("60.125"));
    kani::cover!(parsed.is_ok(), "valid full snapshot parses");
    let quota = match parsed {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let assessment = assess_quota_utilization(Some(&quota), CoverageClass::Fresh);
    assert_eq!(assessment.coverage(), CoverageClass::Fresh);
    let QuotaUtilizationValue::Known(ratio) = assessment.value() else {
        assert!(false);
        return;
    };
    assert_eq!(ratio.usage().coefficient(), 60_125);
    assert_eq!(ratio.usage().scale(), 3);
    assert_eq!(ratio.limit().coefficient(), 10_025);
    assert_eq!(ratio.limit().scale(), 2);
    kani::cover!(assessment.value() == QuotaUtilizationValue::Known(ratio));
}

#[kani::proof]
#[kani::unwind(18)]
fn missing_usage_after_success_returns_unknown_without_reusing_the_ratio() {
    let known = parse_case("100.25", Some("60.125"));
    let known = match known {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let accepted = assess_quota_utilization(Some(&known), CoverageClass::Fresh);
    assert!(matches!(accepted.value(), QuotaUtilizationValue::Known(_)));

    let missing_usage = parse_case("100.25", None);
    let missing_usage = match missing_usage {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let rejected = assess_quota_utilization(Some(&missing_usage), CoverageClass::Fresh);
    assert_eq!(rejected.coverage(), CoverageClass::Fresh);
    assert_eq!(rejected.value(), QuotaUtilizationValue::Unknown);
    assert_ne!(rejected, accepted);
    kani::cover!(rejected.value() == QuotaUtilizationValue::Unknown);

    let absent = assess_quota_utilization(None, CoverageClass::Fresh);
    assert_eq!(absent.coverage(), CoverageClass::Fresh);
    assert_eq!(absent.value(), QuotaUtilizationValue::Unknown);
    assert_ne!(absent, accepted);
    kani::cover!(absent.value() == QuotaUtilizationValue::Unknown);
}

#[kani::proof]
#[kani::unwind(18)]
fn zero_limit_is_undefined_and_adjacent_valid_quantities_are_exact() {
    let zero_limit = parse_case("0", Some("1"));
    let zero_limit = match zero_limit {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(zero_limit.limit.coefficient(), 0);
    assert!(matches!(zero_limit.usage, QuotaUsage::Known(_)));
    let undefined = assess_quota_utilization(Some(&zero_limit), CoverageClass::Fresh);
    assert_eq!(undefined.value(), QuotaUtilizationValue::Undefined);
    kani::cover!(undefined.value() == QuotaUtilizationValue::Undefined);

    let missing_at_zero = parse_case("0", None);
    let missing_at_zero = match missing_at_zero {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let missing_at_zero_assessment =
        assess_quota_utilization(Some(&missing_at_zero), CoverageClass::Fresh);
    assert_eq!(
        missing_at_zero_assessment.value(),
        QuotaUtilizationValue::Unknown,
    );
    kani::cover!(missing_at_zero_assessment.value() == QuotaUtilizationValue::Unknown);

    let smallest_positive = parse_case("0.000001", Some("0"));
    let smallest_positive = match smallest_positive {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let known_zero = assess_quota_utilization(Some(&smallest_positive), CoverageClass::Fresh);
    let QuotaUtilizationValue::Known(ratio) = known_zero.value() else {
        assert!(false);
        return;
    };
    assert_eq!(ratio.usage().coefficient(), 0);
    assert_eq!(ratio.usage().scale(), 0);
    assert_eq!(ratio.limit().coefficient(), 1);
    assert_eq!(ratio.limit().scale(), 6);
    kani::cover!(known_zero.value() == QuotaUtilizationValue::Known(ratio));

    let adjacent_fraction = parse_case("1.000001", Some("0.999999"));
    let adjacent_fraction = match adjacent_fraction {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let adjacent_assessment =
        assess_quota_utilization(Some(&adjacent_fraction), CoverageClass::Fresh);
    let QuotaUtilizationValue::Known(adjacent_ratio) = adjacent_assessment.value() else {
        assert!(false);
        return;
    };
    assert_eq!(adjacent_ratio.usage().coefficient(), 999_999);
    assert_eq!(adjacent_ratio.usage().scale(), 6);
    assert_eq!(adjacent_ratio.limit().coefficient(), 1_000_001);
    assert_eq!(adjacent_ratio.limit().scale(), 6);
}

#[kani::proof]
#[kani::unwind(18)]
fn nonfresh_coverage_preserves_each_class_without_publishing_utilization() {
    let parsed = parse_case("100.25", Some("60.125"));
    let quota = match parsed {
        Ok(quota) => quota,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let stale = assess_quota_utilization(Some(&quota), CoverageClass::Stale);
    assert_eq!(stale.coverage(), CoverageClass::Stale);
    assert_eq!(stale.value(), QuotaUtilizationValue::Unknown);
    kani::cover!(stale.value() == QuotaUtilizationValue::Unknown);

    let partial = assess_quota_utilization(Some(&quota), CoverageClass::Partial);
    assert_eq!(partial.coverage(), CoverageClass::Partial);
    assert_eq!(partial.value(), QuotaUtilizationValue::Unknown);
    kani::cover!(partial.value() == QuotaUtilizationValue::Unknown);

    let no_coverage = assess_quota_utilization(Some(&quota), CoverageClass::NoCoverage);
    assert_eq!(no_coverage.coverage(), CoverageClass::NoCoverage);
    assert_eq!(no_coverage.value(), QuotaUtilizationValue::Unknown);
    kani::cover!(no_coverage.value() == QuotaUtilizationValue::Unknown);

    let unreadable = assess_quota_utilization(Some(&quota), CoverageClass::Unreadable);
    assert_eq!(unreadable.coverage(), CoverageClass::Unreadable);
    assert_eq!(unreadable.value(), QuotaUtilizationValue::Unknown);
    kani::cover!(unreadable.value() == QuotaUtilizationValue::Unknown);
}

#[kani::proof]
#[kani::unwind(48)]
fn invalid_neighboring_inputs_are_rejected_at_the_real_public_boundary() {
    let case = match kani::any::<u8>() {
        0 => 0_u8,
        1 => 1,
        2 => 2,
        3 => 3,
        4 => 4,
        5 => 5,
        6 => 6,
        7 => 7,
        8 => 8,
        _ => 9,
    };
    kani::cover!(case == 0, "empty limit rejected");
    kani::cover!(case == 1, "negative limit rejected");
    kani::cover!(case == 2, "nonnumeric limit rejected");
    kani::cover!(case == 3, "excess precision limit rejected");
    kani::cover!(case == 4, "negative usage rejected");
    kani::cover!(case == 5, "nonnumeric usage rejected");
    kani::cover!(case == 6, "maximum supported coefficient accepted");
    kani::cover!(case == 7, "one digit above maximum coefficient rejected");
    kani::cover!(case == 8, "normal positive quantities accepted");
    kani::cover!(case == 9, "maximum usage and limit accepted");
    let input = match case {
        0 => ("", Some("1")),
        1 => ("-1", Some("1")),
        2 => ("abc", Some("1")),
        3 => ("1.0000000", Some("1")),
        4 => ("1", Some("-1")),
        5 => ("1", Some("abc")),
        6 => ("99999999999999999999999999999999999999", Some("1")),
        7 => ("100000000000000000000000000000000000000", Some("1")),
        8 => ("1", Some("1")),
        9 => (
            "99999999999999999999999999999999999999",
            Some("99999999999999999999999999999999999999"),
        ),
        _ => ("0", Some("1")),
    };
    let parsed = parse_case(input.0, input.1);
    match case {
        0..=5 | 7 => assert_eq!(parsed, Err(QuotaInputError::InvalidQuantity)),
        6 => {
            let quota = match parsed {
                Ok(quota) => quota,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            assert_eq!(quota.limit.coefficient(), 10_u128.pow(38) - 1,);
            assert_eq!(quota.limit.scale(), 0);
            assert!(matches!(quota.usage, QuotaUsage::Known(_)));
            let assessment = assess_quota_utilization(Some(&quota), CoverageClass::Fresh);
            let QuotaUtilizationValue::Known(ratio) = assessment.value() else {
                assert!(false);
                return;
            };
            assert_eq!(ratio.limit().coefficient(), 10_u128.pow(38) - 1);
            assert_eq!(ratio.limit().scale(), 0);
        }
        8 => {
            let quota = match parsed {
                Ok(quota) => quota,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            let assessment = assess_quota_utilization(Some(&quota), CoverageClass::Fresh);
            let QuotaUtilizationValue::Known(ratio) = assessment.value() else {
                assert!(false);
                return;
            };
            assert_eq!(ratio.usage().coefficient(), 1);
            assert_eq!(ratio.usage().scale(), 0);
            assert_eq!(ratio.limit().coefficient(), 1);
            assert_eq!(ratio.limit().scale(), 0);
        }
        _ => {
            let quota = match parsed {
                Ok(quota) => quota,
                Err(_) => {
                    assert!(false);
                    return;
                }
            };
            let assessment = assess_quota_utilization(Some(&quota), CoverageClass::Fresh);
            let QuotaUtilizationValue::Known(ratio) = assessment.value() else {
                assert!(false);
                return;
            };
            assert_eq!(ratio.usage().coefficient(), 10_u128.pow(38) - 1);
            assert_eq!(ratio.usage().scale(), 0);
            assert_eq!(ratio.limit().coefficient(), 10_u128.pow(38) - 1);
            assert_eq!(ratio.limit().scale(), 0);
        }
    }
}
