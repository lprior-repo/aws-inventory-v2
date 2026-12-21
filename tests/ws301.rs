//! ws301 consumer-boundary integration: exercise the public waste API on
//! deterministic S3 fixtures, asserting that each ID isolates its own evidence,
//! that adverse field removal yields unknown (never zero), and that a rejected
//! case immediately after a valid one leaves no stale successful result.

use inventory_assessment::prices::p01::{Currency, PriceDate};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::waste::ws301::{
    CheckId, Classification, CleanupGuidance, IntakeError, MultipartEvidence, NotAssessedReason,
    POLICY_TABLE, PolicyInput, PolicyOutput, S3PriceContext, assess_all, cleanup_guidance,
};
use inventory_fleet_core::Partition;
use std::sync::LazyLock;

/// AWS storage accounting scale: bytes per GiB (2^30).
const GIB: i128 = 1_073_741_824;
const THRESHOLD: i128 = 100;
const LOOKBACK_DAYS: i128 = 30;

/// Deployed S3 fixture, ID 1 (`ws301.abandoned_multipart_bytes`): a bucket
/// holding 5 GiB of incomplete multipart upload parts whose oldest part is 45
/// days old, an abort rule, and no protection. At the dated fixture rate of
/// USD 0.023/GB-month the priced component is USD 0.115 per month; the present
/// rule keeps the hygiene ID out of this result.
fn abandoned_bucket() -> MultipartEvidence {
    MultipartEvidence {
        incomplete_part_bytes: 5 * GIB,
        oldest_part_age_days: Some(45),
        standard_storage: Some(true),
        has_abort_rule: Some(true),
        protection: None,
    }
}

/// Deployed S3 fixture, ID 2 (`ws301.incomplete_multipart_policy_gap`): a
/// bucket without a lifecycle `AbortIncompleteMultipartUpload` rule.
fn policy_gap_bucket() -> MultipartEvidence {
    MultipartEvidence {
        incomplete_part_bytes: 0,
        oldest_part_age_days: None,
        standard_storage: Some(true),
        has_abort_rule: Some(false),
        protection: None,
    }
}

const CURRENT_PERIOD: &str = "2026-12";
const S3_STANDARD_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARDTERM":{"offerTermCode":"S3STANDARDTERM","sku":"S3STANDARD","effectiveDate":"2026-12-01T00:00:00Z","priceDimensions":{"S3STANDARDTERM.MONTH":{"rateCode":"S3STANDARDTERM.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;

fn test_price_context() -> S3PriceContext<'static> {
    static INDEX: LazyLock<(inventory_core::inventory::Region, PriceIndex)> = LazyLock::new(|| {
        let region =
            inventory_core::inventory::Region::parse("us-east-1").expect("valid fixture region");
        let index = ingest_offer_file(Partition::Aws, region.clone(), S3_STANDARD_OFFER)
            .expect("valid S3 price fixture");
        (region, index)
    });
    let (region, index) = &*INDEX;
    S3PriceContext {
        index,
        region,
        sku: "S3STANDARD",
        dimension_code: "S3STANDARDTERM.MONTH",
        dimensions: &[
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonS3"),
            ("storageClass", "General Purpose"),
        ],
        term_attributes: &[],
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        tier: 0,
        at: PriceInstant::parse("2026-12-20T00:00:00Z").expect("valid fixture instant"),
    }
}

fn input(evidence: &'static str, observation: MultipartEvidence) -> PolicyInput<'static> {
    PolicyInput {
        subject: "bucket-1",
        evidence,
        period: CURRENT_PERIOD,
        observation,
        price: Some(test_price_context()),
    }
}

fn assess_one(
    evidence: &'static str,
    observation: MultipartEvidence,
) -> Vec<PolicyOutput<'static>> {
    assess_all(
        &[input(evidence, observation)],
        CURRENT_PERIOD,
        LOOKBACK_DAYS,
        THRESHOLD,
    )
    .expect("current fixture must be accepted")
}

fn classification(outputs: &[PolicyOutput<'_>], check_id: CheckId) -> Option<Classification> {
    outputs
        .iter()
        .find(|output| output.check_id == check_id)
        .map(|output| output.classification)
}

fn abandoned_classification(outputs: &[PolicyOutput<'_>]) -> Option<Classification> {
    classification(outputs, CheckId::AbandonedMultipartBytes)
}

fn only_output<'a>(outputs: &[PolicyOutput<'a>]) -> PolicyOutput<'a> {
    assert_eq!(outputs.len(), 1, "expected exactly one published ID");
    outputs.first().copied().expect("length checked above")
}

#[test]
fn abandoned_multipart_bytes_id_isolated_with_priced_component() {
    let output = only_output(&assess_one("evidence-abandoned", abandoned_bucket()));
    assert_eq!(output.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(output.check_id.as_str(), "ws301.abandoned_multipart_bytes");
    assert_eq!(output.subject, "bucket-1");
    assert_eq!(output.evidence, "evidence-abandoned");
    let price = output.price.expect("priced outcome retains resolved offer");
    assert_eq!(price.sku, "S3STANDARD");
    assert_eq!(price.dimension_code, "S3STANDARDTERM.MONTH");
    assert_eq!(price.term_type, "OnDemand");
    assert_eq!(price.tier, 0);
    assert_eq!(price.currency, Currency::USD);
    assert_eq!(price.monthly_rate_scaled, 230_000_000);
    assert_eq!(
        price.source_date,
        PriceDate::new(2026, 12, 15).expect("valid date")
    );
    assert_eq!(
        price.rate_date,
        PriceDate::new(2026, 12, 1).expect("valid date")
    );
    assert_eq!(
        price.source_sha256,
        test_price_context().index.source_sha256()
    );
    assert_eq!(
        output.classification,
        Classification::Priced {
            monthly_savings: 1_150_000_000
        }
    );
    assert_eq!(output.check_id.policy().eligible_kind, "AWS::S3::Bucket");
    assert!(
        output
            .check_id
            .policy()
            .aws_source
            .contains("ListMultipartUploads")
    );
    assert!(output.check_id.policy().units.contains("bytes"));
    assert!(
        output
            .check_id
            .policy()
            .remediation
            .contains("abort abandoned parts")
    );
}

#[test]
fn policy_gap_id_isolated_hygiene_only_no_billing_claim() {
    let output = only_output(&assess_one("evidence-policy-gap", policy_gap_bucket()));
    assert_eq!(output.check_id, CheckId::IncompleteMultipartPolicyGap);
    assert_eq!(
        output.check_id.as_str(),
        "ws301.incomplete_multipart_policy_gap"
    );
    assert_eq!(output.evidence, "evidence-policy-gap");
    assert_eq!(output.classification, Classification::PolicyGap);
    assert!(
        output.price.is_none(),
        "policy gaps never carry billing evidence"
    );
    assert!(!matches!(
        output.classification,
        Classification::Priced { .. } | Classification::BelowThreshold { .. }
    ));
    assert_eq!(
        output.check_id.policy().aws_source,
        "S3 GetBucketLifecycleConfiguration"
    );
    assert!(output.check_id.policy().units.contains("no billing units"));
    assert!(
        output
            .check_id
            .policy()
            .remediation
            .contains("AbortIncompleteMultipartUpload")
    );
}

#[test]
fn removing_the_age_field_yields_unknown_not_zero_no_savings() {
    let mut ev = abandoned_bucket();
    ev.oldest_part_age_days = None;
    let outputs = assess_one("evidence-missing-age", ev);
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::MissingAgeEvidence
        ))
    );
    assert!(!matches!(
        abandoned_classification(&outputs),
        Some(Classification::Priced { .. } | Classification::BelowThreshold { .. })
    ));
}

#[test]
fn removing_the_rate_yields_an_explicit_unpriced_reason() {
    let missing_rate = PolicyInput {
        price: None,
        ..input("evidence-missing-rate", abandoned_bucket())
    };
    let outputs = assess_all(&[missing_rate], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("missing rate is an assessment outcome");
    assert_eq!(
        only_output(&outputs).classification,
        Classification::NotAssessed(NotAssessedReason::MissingPriceContext)
    );
}

#[test]
fn wrong_currency_and_expired_offer_are_not_assessed() {
    let mut wrong_currency = test_price_context();
    wrong_currency.currency = Currency::EUR;
    let input = PolicyInput {
        price: Some(wrong_currency),
        ..input("evidence-wrong-currency", abandoned_bucket())
    };
    let outputs = assess_all(&[input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("wrong currency is an explicit unpriced result");
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::UnpricedCurrency
        ))
    );
    assert!(outputs.iter().all(|output| output.price.is_none()));

    let mut expired = test_price_context();
    expired.at = PriceInstant::parse("2027-01-01T00:00:00Z").expect("valid instant");
    let input = PolicyInput {
        price: Some(expired),
        ..input("evidence-expired-offer", abandoned_bucket())
    };
    let outputs = assess_all(&[input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("expired offer is an explicit unpriced result");
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::UnpricedEffectiveDate
        ))
    );
    assert!(outputs.iter().all(|output| output.price.is_none()));
}

#[test]
fn price_instant_must_match_current_period_label() {
    let accepted_before = assess_one("evidence-period-mismatch", abandoned_bucket());
    assert_eq!(accepted_before.len(), 1);
    assert!(accepted_before[0].price.is_some());

    let january_offer = br#"{"formatVersion":"v1.0","publicationDate":"2027-01-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARDTERM":{"offerTermCode":"S3STANDARDTERM","sku":"S3STANDARD","effectiveDate":"2027-01-01T00:00:00Z","priceDimensions":{"S3STANDARDTERM.MONTH":{"rateCode":"S3STANDARDTERM.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;
    let region = inventory_core::inventory::Region::parse("us-east-1").expect("valid region");
    let index = ingest_offer_file(Partition::Aws, region.clone(), january_offer)
        .expect("valid January S3 price fixture");
    let mut january = test_price_context();
    january.index = &index;
    january.region = &region;
    january.at = PriceInstant::parse("2027-01-20T00:00:00Z").expect("valid instant");
    let stale_label = PolicyInput {
        price: Some(january),
        ..input("evidence-period-mismatch", abandoned_bucket())
    };

    let outputs = assess_all(&[stale_label], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("period mismatch is an explicit unpriced result");
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::InvalidPriceContext
        ))
    );
    assert!(outputs.iter().all(|output| output.price.is_none()));
    let accepted_after = assess_one("evidence-period-mismatch", abandoned_bucket());
    assert_eq!(accepted_after, accepted_before);
}

#[test]
fn successful_rejected_then_repeated_successful_public_intake_has_no_stale_result() {
    let accepted = input("evidence-replay", abandoned_bucket());
    let first = assess_all(&[accepted], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("valid call is accepted");
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].check_id, CheckId::AbandonedMultipartBytes);
    assert!(first[0].price.is_some());

    let rejected = PolicyInput {
        period: "2026-11",
        ..accepted
    };
    assert_eq!(
        assess_all(&[rejected], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        Err(IntakeError::StalePeriod)
    );

    let repeated = assess_all(&[accepted], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("a rejected prior call cannot contaminate a later call");
    assert_eq!(repeated, first);
}

#[test]
fn future_price_source_cannot_authorize_savings() {
    let mut future_source = test_price_context();
    future_source.at = PriceInstant::parse("2026-12-10T00:00:00Z").expect("valid instant");
    let input = PolicyInput {
        price: Some(future_source),
        ..input("evidence-future-price", abandoned_bucket())
    };
    let outputs = assess_all(&[input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("future source is an explicit unpriced result");
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::InvalidPriceContext
        ))
    );
    assert!(outputs.iter().all(|output| output.price.is_none()));
}

#[test]
fn removing_the_rule_observation_yields_unknown_no_gap_claim() {
    let mut ev = policy_gap_bucket();
    ev.has_abort_rule = None;
    let output = only_output(&assess_one("evidence-missing-rule", ev));
    assert_eq!(output.check_id, CheckId::IncompleteMultipartPolicyGap);
    assert_eq!(
        output.classification,
        Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence)
    );
}

#[test]
fn active_counterexample_younger_than_lookback_matches_nothing() {
    let mut ev = abandoned_bucket();
    ev.oldest_part_age_days = Some(LOOKBACK_DAYS - 1);
    assert!(assess_one("evidence-too-young", ev).is_empty());
}

#[test]
fn public_intake_threshold_and_lookback_are_exact_on_both_sides() {
    let at_lookback = MultipartEvidence {
        oldest_part_age_days: Some(LOOKBACK_DAYS),
        ..abandoned_bucket()
    };
    assert_eq!(
        only_output(&assess_one("evidence-at-lookback", at_lookback)).classification,
        Classification::Priced {
            monthly_savings: 1_150_000_000
        }
    );

    let at_threshold = assess_all(
        &[input("evidence-at-threshold", abandoned_bucket())],
        CURRENT_PERIOD,
        LOOKBACK_DAYS,
        115,
    )
    .expect("threshold fixture must be accepted");
    assert_eq!(
        only_output(&at_threshold).classification,
        Classification::Priced {
            monthly_savings: 1_150_000_000
        }
    );
    let below_threshold = assess_all(
        &[input("evidence-below-threshold", abandoned_bucket())],
        CURRENT_PERIOD,
        LOOKBACK_DAYS,
        116,
    )
    .expect("threshold fixture must be accepted");
    assert!(below_threshold.is_empty());
}

#[test]
fn public_intake_valid_then_rejected_then_recovered_preserves_the_result() {
    let before = assess_one("evidence-valid", abandoned_bucket());
    assert_eq!(
        abandoned_classification(&before),
        Some(Classification::Priced {
            monthly_savings: 1_150_000_000
        })
    );

    let stale = PolicyInput {
        period: "2026-11",
        ..input("evidence-rejected", abandoned_bucket())
    };
    assert_eq!(
        assess_all(&[stale], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        Err(IntakeError::StalePeriod)
    );

    let mut unknown = abandoned_bucket();
    unknown.oldest_part_age_days = None;
    let during = assess_one("evidence-unknown", unknown);
    assert_eq!(
        abandoned_classification(&during),
        Some(Classification::NotAssessed(
            NotAssessedReason::MissingAgeEvidence
        ))
    );

    let recovered = assess_one("evidence-valid", abandoned_bucket());
    assert_eq!(recovered, before);
}

#[test]
fn public_intake_adverse_fields_never_fabricate_a_match() {
    let missing_rate = PolicyInput {
        price: None,
        ..input("evidence-missing-rate", abandoned_bucket())
    };
    let outputs = assess_all(&[missing_rate], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("missing rate is an assessment outcome, not an intake error");
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::MissingPriceContext
        ))
    );

    let mut missing_rule = abandoned_bucket();
    missing_rule.has_abort_rule = None;
    let outputs = assess_one("evidence-missing-rule", missing_rule);
    assert_eq!(
        outputs
            .iter()
            .find(|output| output.check_id == CheckId::IncompleteMultipartPolicyGap)
            .map(|output| output.classification),
        Some(Classification::NotAssessed(
            NotAssessedReason::MissingPolicyEvidence
        ))
    );

    let mut negative = abandoned_bucket();
    negative.incomplete_part_bytes = -1;
    assert_eq!(
        abandoned_classification(&assess_one("evidence-negative", negative)),
        Some(Classification::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );
    let mut zero = abandoned_bucket();
    zero.incomplete_part_bytes = 0;
    assert!(assess_one("evidence-zero", zero).is_empty());
}

#[test]
fn public_intake_protection_or_retention_blocks_guidance_not_the_priced_component() {
    let mut ev = abandoned_bucket();
    // The observed flag represents either bucket protection or retention.
    ev.protection = Some(true);
    let outputs = assess_one("evidence-protection-or-retention", ev);
    let output = only_output(&outputs);
    assert_eq!(output.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(
        output.classification,
        Classification::Priced {
            monthly_savings: 1_150_000_000
        }
    );
    assert_eq!(output.cleanup_guidance, CleanupGuidance::Blocked);
    assert_eq!(cleanup_guidance(Some(false)), CleanupGuidance::Allowed);
    assert_eq!(cleanup_guidance(None), CleanupGuidance::Unknown);
}

#[test]
fn public_intake_unknown_protection_never_authorizes_guidance() {
    let outputs = assess_one("evidence-unknown-protection", abandoned_bucket());
    assert_eq!(
        only_output(&outputs).cleanup_guidance,
        CleanupGuidance::Unknown
    );
}

#[test]
fn public_intake_deduplicates_only_exact_duplicates() {
    let mut both_ids = abandoned_bucket();
    both_ids.has_abort_rule = Some(false);
    let record = input("evidence-1", both_ids);
    let outputs = assess_all(&[record, record], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD)
        .expect("identical records must deduplicate");
    assert_eq!(outputs.len(), 2);
    assert_eq!(
        outputs
            .iter()
            .filter(|output| output.check_id == CheckId::AbandonedMultipartBytes)
            .count(),
        1
    );
    assert_eq!(
        outputs
            .iter()
            .filter(|output| output.check_id == CheckId::IncompleteMultipartPolicyGap)
            .count(),
        1
    );
}

#[test]
fn public_intake_rejects_conflicts_without_first_wins_or_partial_publication() {
    let record = input("evidence-1", abandoned_bucket());
    let mut changed = abandoned_bucket();
    changed.incomplete_part_bytes = 6 * GIB;
    assert_eq!(
        assess_all(
            &[record, input("evidence-1", changed)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        Err(IntakeError::ConflictingRecords)
    );
    assert_eq!(
        assess_all(
            &[record, input("evidence-2", abandoned_bucket())],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        Err(IntakeError::ConflictingRecords)
    );
    // The first record is below this threshold and would not be published;
    // it must still conflict with the later priced observation.
    assert_eq!(
        assess_all(
            &[record, input("evidence-1", changed)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            116,
        ),
        Err(IntakeError::ConflictingRecords)
    );
}

#[test]
fn public_intake_rejects_stale_or_incomplete_identity() {
    let stale = PolicyInput {
        period: "2026-11",
        ..input("evidence-1", abandoned_bucket())
    };
    assert_eq!(
        assess_all(
            &[input("evidence-valid", abandoned_bucket()), stale],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        Err(IntakeError::StalePeriod)
    );
    let incomplete = [
        PolicyInput {
            evidence: "",
            ..input("evidence-1", abandoned_bucket())
        },
        PolicyInput {
            period: "",
            ..input("evidence-1", abandoned_bucket())
        },
        PolicyInput {
            subject: "",
            ..input("evidence-1", abandoned_bucket())
        },
    ];
    for rejected in incomplete {
        assert_eq!(
            assess_all(&[rejected], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
            Err(IntakeError::MissingIdentity)
        );
    }
}

#[test]
fn registration_keys_are_stable() {
    assert_eq!(POLICY_TABLE.len(), 2);
    assert_eq!(
        POLICY_TABLE[0].check_id.as_str(),
        "ws301.abandoned_multipart_bytes"
    );
    assert_eq!(
        POLICY_TABLE[1].check_id.as_str(),
        "ws301.incomplete_multipart_policy_gap"
    );
    for spec in POLICY_TABLE.iter() {
        assert_eq!(spec.eligible_kind, "AWS::S3::Bucket");
        assert!(!spec.aws_source.is_empty());
        assert!(!spec.units.is_empty());
        assert!(!spec.evidenced_signal.is_empty());
        assert!(!spec.threshold.is_empty());
        assert!(!spec.lookback.is_empty());
        assert!(!spec.exclusions.is_empty());
        assert!(!spec.remediation.is_empty());
    }
}
