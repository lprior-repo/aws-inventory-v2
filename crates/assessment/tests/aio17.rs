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

use std::error::Error;

use inventory_assessment::evidence::fact::CoverageClass;
use inventory_assessment::ops::quota_utilization::{
    QuotaUtilizationAssessment, QuotaUtilizationValue, assess_quota_snapshot,
    assess_quota_utilization,
};
use inventory_assessment::ops::quota_value::{
    QuotaInputError, QuotaSnapshotRecord, QuotaUsage, QuotaValue, parse_quota_value,
};

fn quota(limit: &str, usage: Option<&str>) -> Result<QuotaValue, QuotaInputError> {
    parse_quota_value(&QuotaSnapshotRecord {
        code: "L-1",
        account: "123456789012",
        region: "us-west-2",
        limit,
        usage,
        unit: "requests/second",
    })
}

fn snapshot<'a>(limit: &'a str, usage: Option<&'a str>) -> QuotaSnapshotRecord<'a> {
    QuotaSnapshotRecord {
        code: "L-1",
        account: "123456789012",
        region: "us-west-2",
        limit,
        usage,
        unit: "requests/second",
    }
}

fn ratio_parts(assessment: &QuotaUtilizationAssessment) -> Option<(u128, u8, u128, u8)> {
    match assessment.value() {
        QuotaUtilizationValue::Known(ratio) => Some((
            ratio.usage().coefficient(),
            ratio.usage().scale(),
            ratio.limit().coefficient(),
            ratio.limit().scale(),
        )),
        QuotaUtilizationValue::Unknown | QuotaUtilizationValue::Undefined => None,
    }
}

#[test]
fn fresh_known_usage_and_positive_limit_preserve_the_exact_ratio() -> Result<(), Box<dyn Error>> {
    let value = quota("100.25", Some("60.125"))?;
    let assessment = assess_quota_utilization(Some(&value), CoverageClass::Fresh);

    assert_eq!(assessment.coverage(), CoverageClass::Fresh);
    assert!(matches!(
        assessment.value(),
        QuotaUtilizationValue::Known(_)
    ));
    assert_eq!(ratio_parts(&assessment), Some((60_125, 3, 10_025, 2)));
    Ok(())
}

#[test]
fn replay_is_identical_and_missing_evidence_after_success_is_unknown() -> Result<(), Box<dyn Error>>
{
    let known = quota("100.25", Some("60.125"))?;
    let accepted = assess_quota_utilization(Some(&known), CoverageClass::Fresh);
    let replay = assess_quota_utilization(Some(&known), CoverageClass::Fresh);

    assert_eq!(replay, accepted);
    assert_eq!(ratio_parts(&replay), Some((60_125, 3, 10_025, 2)));

    let missing_usage = quota("100.25", None)?;
    assert_eq!(missing_usage.usage, QuotaUsage::Unknown);
    let rejected = assess_quota_utilization(Some(&missing_usage), CoverageClass::Fresh);
    assert_ne!(rejected, accepted);
    assert_eq!(rejected.coverage(), CoverageClass::Fresh);
    assert_eq!(rejected.value(), QuotaUtilizationValue::Unknown);
    assert_eq!(ratio_parts(&rejected), None);

    let absent_quota = assess_quota_utilization(None, CoverageClass::Fresh);
    assert_eq!(absent_quota.coverage(), CoverageClass::Fresh);
    assert_eq!(absent_quota.value(), QuotaUtilizationValue::Unknown);
    assert_eq!(ratio_parts(&absent_quota), None);

    let partial_absent_quota = assess_quota_utilization(None, CoverageClass::Partial);
    assert_eq!(partial_absent_quota.coverage(), CoverageClass::Partial);
    assert_eq!(partial_absent_quota.value(), QuotaUtilizationValue::Unknown);
    assert_eq!(ratio_parts(&partial_absent_quota), None);

    let zero_limit = quota("0", Some("1"))?;
    let undefined = assess_quota_utilization(Some(&zero_limit), CoverageClass::Fresh);
    assert_eq!(undefined.coverage(), CoverageClass::Fresh);
    assert_eq!(undefined.value(), QuotaUtilizationValue::Undefined);
    assert_eq!(ratio_parts(&undefined), None);

    let recovered = assess_quota_utilization(Some(&known), CoverageClass::Fresh);
    assert_eq!(recovered, accepted);
    assert_ne!(recovered, rejected);
    assert_ne!(recovered, undefined);
    assert_eq!(ratio_parts(&recovered), Some((60_125, 3, 10_025, 2)));
    Ok(())
}

#[test]
fn nonfresh_coverage_never_presents_known_usage_as_utilization() -> Result<(), Box<dyn Error>> {
    let value = quota("100.25", Some("60.125"))?;

    for coverage in [
        CoverageClass::Stale,
        CoverageClass::Partial,
        CoverageClass::NoCoverage,
        CoverageClass::Unreadable,
    ] {
        let assessment = assess_quota_utilization(Some(&value), coverage);
        assert_eq!(assessment.coverage(), coverage);
        assert_eq!(assessment.value(), QuotaUtilizationValue::Unknown);
        assert_eq!(ratio_parts(&assessment), None);
    }
    Ok(())
}

#[test]
fn zero_limit_is_undefined_while_known_zero_usage_and_positive_limit_are_known()
-> Result<(), Box<dyn Error>> {
    let zero_limit = quota("0", Some("1"))?;
    let undefined = assess_quota_utilization(Some(&zero_limit), CoverageClass::Fresh);
    assert_eq!(undefined.value(), QuotaUtilizationValue::Undefined);
    assert_eq!(ratio_parts(&undefined), None);

    let record = snapshot("0", Some("1"));
    let fresh = assess_quota_snapshot(&record, CoverageClass::Fresh)?;
    assert_eq!(fresh.coverage(), CoverageClass::Fresh);
    assert_eq!(fresh.value(), QuotaUtilizationValue::Undefined);
    assert_eq!(ratio_parts(&fresh), None);

    let partial = assess_quota_snapshot(&record, CoverageClass::Partial)?;
    assert_eq!(partial.coverage(), CoverageClass::Partial);
    assert_eq!(partial.value(), QuotaUtilizationValue::Unknown);
    assert_eq!(ratio_parts(&partial), None);

    let zero_limit_and_usage = quota("0", Some("0"))?;
    assert_eq!(
        assess_quota_utilization(Some(&zero_limit_and_usage), CoverageClass::Fresh).value(),
        QuotaUtilizationValue::Undefined
    );

    let zero_usage = quota("1", Some("0"))?;
    let known_zero = assess_quota_utilization(Some(&zero_usage), CoverageClass::Fresh);
    assert!(matches!(
        known_zero.value(),
        QuotaUtilizationValue::Known(_)
    ));
    assert_eq!(ratio_parts(&known_zero), Some((0, 0, 1, 0)));

    let smallest_positive_limit = quota("0.000001", Some("0.000001"))?;
    let boundary = assess_quota_utilization(Some(&smallest_positive_limit), CoverageClass::Fresh);
    assert!(matches!(boundary.value(), QuotaUtilizationValue::Known(_)));
    assert_eq!(ratio_parts(&boundary), Some((1, 6, 1, 6)));

    let adjacent_fractional_boundary = quota("1.000001", Some("0.999999"))?;
    let consumed_boundary =
        assess_quota_utilization(Some(&adjacent_fractional_boundary), CoverageClass::Fresh);
    assert_eq!(
        ratio_parts(&consumed_boundary),
        Some((999_999, 6, 1_000_001, 6))
    );

    let missing_usage_at_zero_limit = quota("0", None)?;
    assert_eq!(
        assess_quota_utilization(Some(&missing_usage_at_zero_limit), CoverageClass::Fresh).value(),
        QuotaUtilizationValue::Unknown
    );
    Ok(())
}

#[test]
fn known_usage_with_absent_limit_is_unknown_at_the_snapshot_boundary() -> Result<(), Box<dyn Error>>
{
    let assessment = assess_quota_snapshot(&snapshot("", Some("60.125")), CoverageClass::Fresh)?;

    assert_eq!(assessment.coverage(), CoverageClass::Fresh);
    assert_eq!(assessment.value(), QuotaUtilizationValue::Unknown);
    assert_eq!(ratio_parts(&assessment), None);
    Ok(())
}

#[test]
fn malformed_nonempty_limit_is_rejected_at_the_snapshot_boundary() -> Result<(), Box<dyn Error>> {
    let known = assess_quota_snapshot(&snapshot("100.25", Some("60.125")), CoverageClass::Fresh)?;
    assert_eq!(known.coverage(), CoverageClass::Fresh);
    assert_eq!(ratio_parts(&known), Some((60_125, 3, 10_025, 2)));

    let stale = assess_quota_snapshot(&snapshot("100.25", Some("60.125")), CoverageClass::Stale)?;
    assert_eq!(stale.coverage(), CoverageClass::Stale);
    assert_eq!(stale.value(), QuotaUtilizationValue::Unknown);
    assert_eq!(ratio_parts(&stale), None);

    assert_eq!(
        assess_quota_snapshot(&snapshot("abc", Some("60.125")), CoverageClass::Fresh).err(),
        Some(QuotaInputError::InvalidQuantity)
    );

    let recovered =
        assess_quota_snapshot(&snapshot("100.25", Some("60.125")), CoverageClass::Fresh)?;
    assert_eq!(recovered.coverage(), CoverageClass::Fresh);
    assert_eq!(ratio_parts(&recovered), Some((60_125, 3, 10_025, 2)));
    Ok(())
}

#[test]
fn malformed_limit_is_rejected_instead_of_becoming_a_utilization() -> Result<(), Box<dyn Error>> {
    let accepted = quota("100.25", Some("60.125"))?;
    let assessment = assess_quota_utilization(Some(&accepted), CoverageClass::Fresh);
    assert!(matches!(
        assessment.value(),
        QuotaUtilizationValue::Known(_)
    ));

    for limit in ["", "-1", "abc", ".5", "1.", "1e3", "1.0000001"] {
        assert_eq!(
            quota(limit, Some("60.125")).err(),
            Some(QuotaInputError::InvalidQuantity),
            "limit {limit:?}"
        );
    }

    for malformed in ["-1", "abc", "", ".5", "1.", "1e3", "1.0000001"] {
        assert_eq!(
            quota("100.25", Some(malformed)).err(),
            Some(QuotaInputError::InvalidQuantity),
            "usage {malformed:?}"
        );
    }
    Ok(())
}
