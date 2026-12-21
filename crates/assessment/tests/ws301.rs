//! ws301 consumer-boundary integration: exercise the public waste API on
//! deterministic S3 fixtures, asserting that each ID isolates its own evidence,
//! that adverse field removal yields unknown (never zero), and that a rejected
//! case immediately after a valid one leaves no stale successful result.

use inventory_assessment::evidence::fact::EvidenceReference;
use inventory_assessment::prices::p01::{Currency, PriceDate};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::waste::ws301::{
    BillingTreatment, CheckId, Classification, CleanupGuidance, IntakeError, MultipartEvidence,
    NoBillingReason, NotAssessedReason, POLICY_TABLE, PolicyInput, PolicyOutput, ReportFinding,
    S3PriceContext, assess_all, assess_report, cleanup_guidance,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use std::fmt::Debug;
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

fn test_some<T>(value: Option<T>) -> T {
    assert!(value.is_some(), "expected fixture item to exist");
    match value {
        Some(value) => value,
        None => std::process::abort(),
    }
}

fn fixture_ok<T, E: Debug>(result: Result<T, E>, context: &str) -> T {
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
    match result {
        Ok(value) => value,
        Err(_) => std::process::abort(),
    }
}

fn price_context_for_index<'a>(index: &'a PriceIndex, region: &'a Region) -> S3PriceContext<'a> {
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
        at: fixture_ok(
            PriceInstant::parse("2026-12-20T00:00:00Z"),
            "valid fixture instant",
        ),
    }
}

fn test_price_context() -> S3PriceContext<'static> {
    static INDEX: LazyLock<(inventory_core::inventory::Region, PriceIndex)> = LazyLock::new(|| {
        let region = fixture_ok(
            inventory_core::inventory::Region::parse("us-east-1"),
            "valid fixture region",
        );
        let index = fixture_ok(
            ingest_offer_file(Partition::Aws, region.clone(), S3_STANDARD_OFFER),
            "valid S3 price fixture",
        );
        (region, index)
    });
    let (region, index) = &*INDEX;
    price_context_for_index(index, region)
}

fn bucket() -> &'static ResourceKey {
    static RESOURCE: LazyLock<ResourceKey> = LazyLock::new(|| ResourceKey {
        account: fixture_ok(AccountId::parse("123456789012"), "valid fixture account"),
        region: fixture_ok(Region::parse("us-east-1"), "valid fixture region"),
        kind: fixture_ok(Kind::parse("AWS::S3::Bucket"), "valid fixture kind"),
        id: fixture_ok(ResourceId::parse("bucket-1"), "valid fixture id"),
    });
    &RESOURCE
}

fn input(evidence: &'static str, observation: MultipartEvidence) -> PolicyInput<'static> {
    PolicyInput {
        resource: bucket(),
        partition: Partition::Aws,
        subject: "bucket-1",
        evidence,
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        observed_at_ms: 1_797_724_800_000,
        period: CURRENT_PERIOD,
        observation,
        price: Some(test_price_context()),
    }
}

fn assess_one(
    evidence: &'static str,
    observation: MultipartEvidence,
) -> Vec<PolicyOutput<'static>> {
    fixture_ok(
        assess_all(
            &[input(evidence, observation)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "current fixture must be accepted",
    )
}

fn report_one(
    evidence: &'static str,
    observation: MultipartEvidence,
) -> Vec<ReportFinding<'static>> {
    fixture_ok(
        assess_report(
            &[input(evidence, observation)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "current fixture must be accepted",
    )
}

#[test]
fn public_report_projects_both_findings_without_hygiene_billing() {
    let mut both = abandoned_bucket();
    both.has_abort_rule = Some(false);
    let outputs = report_one("evidence-both", both);
    assert_eq!(outputs.len(), 2);
    let priced = outputs
        .iter()
        .find(|finding| finding.check_id == CheckId::AbandonedMultipartBytes)
        .unwrap_or_else(|| std::process::abort());
    assert_eq!(priced.resource, bucket());
    assert_eq!(priced.partition, Partition::Aws);
    assert_eq!(priced.evidence, "evidence-both");
    assert_eq!(
        priced.evidence_reference,
        EvidenceReference::from_bytes([1; 32])
    );
    assert_eq!(priced.observed_at_ms, 1_797_724_800_000);
    assert_eq!(priced.period, CURRENT_PERIOD);
    assert_eq!(priced.period_key, 202_612);
    let price = match priced.billing {
        BillingTreatment::MonthlySavings { price, .. } => price,
        _ => std::process::abort(),
    };
    assert_eq!(price.monthly_rate_scaled, 230_000_000);
    assert_eq!(
        price.source_sha256,
        test_price_context().index.source_sha256()
    );
    assert!(matches!(
        priced.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            price,
        } if price.region == &priced.resource.region
    ));

    let gap = outputs
        .iter()
        .find(|finding| finding.check_id == CheckId::IncompleteMultipartPolicyGap)
        .unwrap_or_else(|| std::process::abort());
    assert_eq!(gap.resource, bucket());
    assert_eq!(gap.partition, Partition::Aws);
    assert_eq!(gap.evidence, "evidence-both");
    assert_eq!(
        gap.evidence_reference,
        EvidenceReference::from_bytes([1; 32])
    );
    assert_eq!(gap.observed_at_ms, 1_797_724_800_000);
    assert_eq!(gap.period, CURRENT_PERIOD);
    assert_eq!(gap.period_key, 202_612);
    assert_eq!(gap.observation.has_abort_rule, Some(false));
    assert_eq!(
        gap.billing,
        BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
    );
}

#[test]
fn public_report_publishes_standalone_abandoned_multipart_component() {
    let findings = report_one("evidence-abandoned-report", abandoned_bucket());
    assert_eq!(findings.len(), 1);
    let finding = test_some(findings.first());
    assert_eq!(finding.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(finding.check_id.as_str(), "ws301.abandoned_multipart_bytes");
    assert_eq!(finding.resource, bucket());
    assert_eq!(finding.partition, Partition::Aws);
    assert_eq!(finding.evidence, "evidence-abandoned-report");
    assert_eq!(
        finding.evidence_reference,
        EvidenceReference::from_bytes([1; 32])
    );
    assert_eq!(finding.period, CURRENT_PERIOD);
    assert_eq!(finding.period_key, 202_612);
    assert!(matches!(
        finding.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            ..
        }
    ));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0301),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_report_policy_gap_matches_rule_observation(
        has_abort_rule in prop_oneof![Just(None), Just(Some(false)), Just(Some(true))]
    ) {
        let mut observation = policy_gap_bucket();
        observation.has_abort_rule = has_abort_rule;
        let findings = report_one("evidence-policy-rule-property", observation);

        match has_abort_rule {
            Some(true) => prop_assert!(findings.is_empty()),
            Some(false) => {
                prop_assert_eq!(findings.len(), 1);
                let finding = test_some(findings.first());
                prop_assert_eq!(finding.check_id, CheckId::IncompleteMultipartPolicyGap);
                prop_assert_eq!(finding.check_id.as_str(), "ws301.incomplete_multipart_policy_gap");
                prop_assert_eq!(finding.resource, bucket());
                prop_assert_eq!(finding.evidence, "evidence-policy-rule-property");
                prop_assert_eq!(finding.observation.has_abort_rule, Some(false));
                prop_assert_eq!(
                    finding.billing,
                    BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
                );
            }
            None => {
                prop_assert_eq!(findings.len(), 1);
                let finding = test_some(findings.first());
                prop_assert_eq!(finding.check_id, CheckId::IncompleteMultipartPolicyGap);
                prop_assert_eq!(finding.check_id.as_str(), "ws301.incomplete_multipart_policy_gap");
                prop_assert_eq!(finding.resource, bucket());
                prop_assert_eq!(finding.evidence, "evidence-policy-rule-property");
                prop_assert_eq!(finding.observation.has_abort_rule, None);
                prop_assert_eq!(
                    finding.billing,
                    BillingTreatment::NoBilling(NoBillingReason::Unassessed(
                        NotAssessedReason::MissingPolicyEvidence
                    ))
                );
            }
        }
    }
}

#[test]
fn public_report_publishes_standalone_policy_gap_without_billing() {
    let findings = report_one("evidence-policy-gap", policy_gap_bucket());
    assert_eq!(findings.len(), 1);
    let finding = test_some(findings.first());
    assert_eq!(finding.check_id, CheckId::IncompleteMultipartPolicyGap);
    assert_eq!(finding.resource, bucket());
    assert_eq!(finding.evidence, "evidence-policy-gap");
    assert_eq!(finding.observation.has_abort_rule, Some(false));
    assert_eq!(
        finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
    );
}

#[test]
fn public_report_policy_gap_missing_evidence_then_recovery_is_isolated() {
    let accepted = report_one("evidence-policy-gap", policy_gap_bucket());
    assert_eq!(accepted.len(), 1);
    let gap = test_some(accepted.first());
    assert_eq!(gap.check_id, CheckId::IncompleteMultipartPolicyGap);
    assert_eq!(
        gap.check_id.as_str(),
        "ws301.incomplete_multipart_policy_gap"
    );
    assert_eq!(gap.resource, bucket());
    assert_eq!(gap.partition, Partition::Aws);
    assert_eq!(gap.evidence, "evidence-policy-gap");
    assert_eq!(
        gap.evidence_reference,
        EvidenceReference::from_bytes([1; 32])
    );
    assert_eq!(gap.observed_at_ms, 1_797_724_800_000);
    assert_eq!(gap.period, CURRENT_PERIOD);
    assert_eq!(gap.period_key, 202_612);
    assert_eq!(gap.observation.has_abort_rule, Some(false));
    assert_eq!(gap.cleanup_guidance, CleanupGuidance::Unknown);
    assert_eq!(
        gap.billing,
        BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
    );

    let mut missing_observation = policy_gap_bucket();
    missing_observation.has_abort_rule = None;
    let missing = report_one("evidence-policy-gap-missing", missing_observation);
    assert_eq!(missing.len(), 1);
    let missing_finding = test_some(missing.first());
    assert_eq!(
        missing_finding.check_id,
        CheckId::IncompleteMultipartPolicyGap
    );
    assert_eq!(missing_finding.evidence, "evidence-policy-gap-missing");
    assert_eq!(missing_finding.resource, bucket());
    assert_eq!(missing_finding.partition, Partition::Aws);
    assert_eq!(
        missing_finding.evidence_reference,
        EvidenceReference::from_bytes([1; 32])
    );
    assert_eq!(missing_finding.observed_at_ms, 1_797_724_800_000);
    assert_eq!(missing_finding.period, CURRENT_PERIOD);
    assert_eq!(missing_finding.period_key, 202_612);
    assert_eq!(missing_finding.observation.has_abort_rule, None);
    assert_eq!(missing_finding.cleanup_guidance, CleanupGuidance::Unknown);
    assert_eq!(
        missing_finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingPolicyEvidence
        ))
    );

    let recovered = report_one("evidence-policy-gap", policy_gap_bucket());
    assert_eq!(recovered, accepted);
}

#[test]
fn public_report_missing_adverse_evidence_after_success_stays_unassessed_and_recovers() {
    let active = report_one("evidence-ready", abandoned_bucket());
    assert_eq!(active.len(), 1);
    let active_finding = test_some(active.first());
    assert_eq!(active_finding.check_id, CheckId::AbandonedMultipartBytes);
    assert!(matches!(
        active_finding.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            ..
        }
    ));

    let mut incomplete = abandoned_bucket();
    incomplete.has_abort_rule = None;
    incomplete.oldest_part_age_days = None;
    let adverse = report_one("evidence-adverse", incomplete);
    assert_eq!(adverse.len(), 2);
    assert!(adverse.iter().all(|finding| {
        finding.resource == bucket()
            && finding.partition == Partition::Aws
            && finding.evidence == "evidence-adverse"
            && finding.evidence_reference == EvidenceReference::from_bytes([1; 32])
            && matches!(finding.billing, BillingTreatment::NoBilling(_))
    }));
    assert_eq!(
        adverse
            .iter()
            .find(|finding| finding.check_id == CheckId::AbandonedMultipartBytes)
            .map(|finding| finding.billing),
        Some(BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingAgeEvidence
        )))
    );
    assert_eq!(
        adverse
            .iter()
            .find(|finding| finding.check_id == CheckId::IncompleteMultipartPolicyGap)
            .map(|finding| finding.billing),
        Some(BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingPolicyEvidence
        )))
    );
    assert!(
        adverse
            .iter()
            .all(|finding| { matches!(finding.billing, BillingTreatment::NoBilling(_)) })
    );

    let recovered = report_one("evidence-ready", abandoned_bucket());
    assert_eq!(recovered, active);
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
    outputs
        .first()
        .copied()
        .unwrap_or_else(|| std::process::abort())
}

#[test]
fn abandoned_multipart_bytes_id_isolated_with_priced_component() {
    let output = only_output(&assess_one("evidence-abandoned", abandoned_bucket()));
    assert_eq!(output.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(output.check_id.as_str(), "ws301.abandoned_multipart_bytes");
    assert_eq!(output.subject, "bucket-1");
    assert_eq!(output.evidence, "evidence-abandoned");
    let price = output.price.unwrap_or_else(|| std::process::abort());
    assert_eq!(price.sku, "S3STANDARD");
    assert_eq!(price.dimension_code, "S3STANDARDTERM.MONTH");
    assert_eq!(price.term_type, "OnDemand");
    assert_eq!(price.tier, 0);
    assert_eq!(price.currency, Currency::USD);
    assert_eq!(price.monthly_rate_scaled, 230_000_000);
    assert_eq!(
        price.source_date,
        fixture_ok(PriceDate::new(2026, 12, 15), "valid date")
    );
    assert_eq!(
        price.rate_date,
        fixture_ok(PriceDate::new(2026, 12, 1), "valid date")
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
    let outputs = fixture_ok(
        assess_all(&[missing_rate], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "missing rate is an assessment outcome",
    );
    assert_eq!(
        only_output(&outputs).classification,
        Classification::NotAssessed(NotAssessedReason::MissingPriceContext)
    );
}

#[test]
fn public_intake_overflowing_monthly_savings_are_not_a_fabricated_amount() {
    let region = fixture_ok(Region::parse("us-east-1"), "valid fixture region");
    let overflow_offer = fixture_ok(
        String::from_utf8(S3_STANDARD_OFFER.to_vec()),
        "UTF-8 S3 offer fixture",
    )
    .replace(
        "\"USD\":\"0.023\"",
        "\"USD\":\"17014118346046923173168730371.5884105727\"",
    );
    let index = fixture_ok(
        ingest_offer_file(Partition::Aws, region.clone(), overflow_offer.as_bytes()),
        "valid overflowing S3 offer fixture",
    );
    let dimensions = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonS3"),
        ("storageClass", "General Purpose"),
    ];
    let offer = test_some(index.sku("S3STANDARD", &dimensions));
    let rate = test_some(offer.rates().iter().find_map(|rate| rate.as_rate()));
    assert_eq!(rate.amount().scaled_units(), i128::MAX);

    let observation = MultipartEvidence {
        incomplete_part_bytes: 2 * GIB,
        oldest_part_age_days: Some(45),
        standard_storage: Some(true),
        has_abort_rule: Some(true),
        protection: None,
    };
    let record = PolicyInput {
        price: Some(price_context_for_index(&index, &region)),
        ..input("evidence-overflow-resolved-rate", observation)
    };
    let outputs = fixture_ok(
        assess_all(&[record], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "public overflow assessment",
    );
    assert_eq!(outputs.len(), 1);
    let output = only_output(&outputs);
    assert_eq!(output.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(
        output.classification,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    assert!(output.price.is_none());
    assert_eq!(output.observation, observation);

    let findings = fixture_ok(
        assess_report(&[record], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "public overflow report",
    );
    assert_eq!(findings.len(), 1);
    let finding = test_some(findings.first());
    assert_eq!(finding.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(
        finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::ArithmeticOverflow
        ))
    );
    assert_eq!(finding.observation, observation);
}

#[test]
fn wrong_currency_and_expired_offer_are_not_assessed() {
    let mut wrong_currency = test_price_context();
    wrong_currency.currency = Currency::EUR;
    let input = PolicyInput {
        price: Some(wrong_currency),
        ..input("evidence-wrong-currency", abandoned_bucket())
    };
    let outputs = fixture_ok(
        assess_all(&[input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "wrong currency is an explicit unpriced result",
    );
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::UnpricedCurrency
        ))
    );
    assert!(outputs.iter().all(|output| output.price.is_none()));

    let mut expired = test_price_context();
    expired.at = fixture_ok(PriceInstant::parse("2027-01-01T00:00:00Z"), "valid instant");
    let input = PolicyInput {
        price: Some(expired),
        ..input("evidence-expired-offer", abandoned_bucket())
    };
    let outputs = fixture_ok(
        assess_all(&[input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "expired offer is an explicit unpriced result",
    );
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
    assert!(test_some(accepted_before.first()).price.is_some());

    let january_offer = br#"{"formatVersion":"v1.0","publicationDate":"2027-01-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARDTERM":{"offerTermCode":"S3STANDARDTERM","sku":"S3STANDARD","effectiveDate":"2027-01-01T00:00:00Z","priceDimensions":{"S3STANDARDTERM.MONTH":{"rateCode":"S3STANDARDTERM.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;
    let region = fixture_ok(
        inventory_core::inventory::Region::parse("us-east-1"),
        "valid region",
    );
    let index = fixture_ok(
        ingest_offer_file(Partition::Aws, region.clone(), january_offer),
        "valid January S3 price fixture",
    );
    let mut january = price_context_for_index(&index, &region);
    january.at = fixture_ok(PriceInstant::parse("2027-01-20T00:00:00Z"), "valid instant");
    let stale_label = PolicyInput {
        price: Some(january),
        ..input("evidence-period-mismatch", abandoned_bucket())
    };

    let outputs = fixture_ok(
        assess_all(&[stale_label], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "period mismatch is an explicit unpriced result",
    );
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
    let replay_input = input("evidence-replay", abandoned_bucket());
    let first = fixture_ok(
        assess_report(&[replay_input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "valid call is accepted",
    );
    assert_eq!(first.len(), 1);
    let first_finding = test_some(first.first());
    assert_eq!(first_finding.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(first_finding.evidence, "evidence-replay");
    assert!(matches!(
        first_finding.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            ..
        }
    ));

    let missing_age = MultipartEvidence {
        oldest_part_age_days: None,
        ..abandoned_bucket()
    };
    let adverse = fixture_ok(
        assess_report(
            &[input("evidence-missing-age", missing_age)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "missing age remains a typed finding",
    );
    assert_eq!(adverse.len(), 1);
    let adverse_finding = test_some(adverse.first());
    assert_eq!(
        adverse_finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingAgeEvidence
        ))
    );

    let rejected = PolicyInput {
        period: "2026-11",
        ..replay_input
    };
    assert_eq!(
        assess_report(&[rejected], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        Err(IntakeError::StalePeriod)
    );

    let repeated = fixture_ok(
        assess_report(&[replay_input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "a rejected prior call cannot contaminate a later call",
    );
    assert_eq!(repeated, first);
}

#[test]
fn future_price_source_cannot_authorize_savings() {
    let mut future_source = test_price_context();
    future_source.at = fixture_ok(PriceInstant::parse("2026-12-10T00:00:00Z"), "valid instant");
    let input = PolicyInput {
        price: Some(future_source),
        ..input("evidence-future-price", abandoned_bucket())
    };
    let outputs = fixture_ok(
        assess_all(&[input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "future source is an explicit unpriced result",
    );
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

    let at_threshold = fixture_ok(
        assess_all(
            &[input("evidence-at-threshold", abandoned_bucket())],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            115,
        ),
        "threshold fixture must be accepted",
    );
    assert_eq!(
        only_output(&at_threshold).classification,
        Classification::Priced {
            monthly_savings: 1_150_000_000
        }
    );
    let below_threshold = fixture_ok(
        assess_all(
            &[input("evidence-below-threshold", abandoned_bucket())],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            116,
        ),
        "threshold fixture must be accepted",
    );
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
    let outputs = fixture_ok(
        assess_all(&[missing_rate], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "missing rate is an assessment outcome, not an intake error",
    );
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
    let outputs = fixture_ok(
        assess_all(&[record, record], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "identical records must deduplicate",
    );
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
fn public_report_deduplicates_exact_resource_check_period_only() {
    let mut both = abandoned_bucket();
    both.has_abort_rule = Some(false);
    let record = input("evidence-identity", both);
    let findings = fixture_ok(
        assess_report(&[record, record], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "identical report inputs collapse",
    );
    assert_eq!(findings.len(), 2);

    let other_resource = ResourceKey {
        id: fixture_ok(ResourceId::parse("bucket-2"), "valid fixture id"),
        ..bucket().clone()
    };
    let partition_bucket = ResourceKey {
        region: fixture_ok(Region::parse("cn-north-1"), "valid fixture region"),
        ..bucket().clone()
    };
    let other_partition = PolicyInput {
        resource: &partition_bucket,
        partition: Partition::AwsCn,
        price: None,
        ..record
    };
    let other_resource = PolicyInput {
        resource: &other_resource,
        subject: "bucket-2",
        partition: Partition::Aws,
        ..record
    };
    let distinct = fixture_ok(
        assess_report(
            &[record, other_resource],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "different resources are distinct identities",
    );
    assert_eq!(distinct.len(), 4);
    assert!(distinct.iter().any(|finding| {
        finding.resource.id.as_str() == "bucket-1" && finding.partition == Partition::Aws
    }));
    assert!(distinct.iter().any(|finding| {
        finding.resource.id.as_str() == "bucket-2" && finding.partition == Partition::Aws
    }));

    let partition_scoped = fixture_ok(
        assess_report(
            &[record, other_partition],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "partition-specific resource scope is accepted",
    );
    assert_eq!(partition_scoped.len(), 4);
    assert!(partition_scoped.iter().any(|finding| {
        finding.partition == Partition::Aws
            && finding.resource.id.as_str() == "bucket-1"
            && finding.resource.region.as_str() == "us-east-1"
    }));
    assert!(partition_scoped.iter().any(|finding| {
        finding.partition == Partition::AwsCn
            && finding.resource.id.as_str() == "bucket-1"
            && finding.resource.region.as_str() == "cn-north-1"
    }));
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
    let stale_observation = PolicyInput {
        observed_at_ms: 1_793_491_200_000,
        ..input("evidence-stale-observation", abandoned_bucket())
    };
    assert_eq!(
        assess_all(
            &[stale_observation],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD
        ),
        Err(IntakeError::StalePeriod)
    );
    let period_start = PolicyInput {
        observed_at_ms: 1_796_083_200_000,
        ..input("evidence-period-start", abandoned_bucket())
    };
    assert!(assess_all(&[period_start], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD).is_ok());
    let next_period = PolicyInput {
        observed_at_ms: 1_798_761_600_000,
        ..input("evidence-next-period", abandoned_bucket())
    };
    assert_eq!(
        assess_all(&[next_period], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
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
        PolicyInput {
            resource: &ResourceKey {
                id: fixture_ok(ResourceId::parse("other-bucket"), "valid fixture id"),
                ..bucket().clone()
            },
            ..input("evidence-1", abandoned_bucket())
        },
        PolicyInput {
            observed_at_ms: 0,
            ..input("evidence-1", abandoned_bucket())
        },
        PolicyInput {
            evidence_reference: EvidenceReference::from_bytes([0; 32]),
            ..input("evidence-1", abandoned_bucket())
        },
        PolicyInput {
            period: "2026-13",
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
        POLICY_TABLE.first().map(|spec| spec.check_id.as_str()),
        Some("ws301.abandoned_multipart_bytes")
    );
    assert_eq!(
        POLICY_TABLE.get(1).map(|spec| spec.check_id.as_str()),
        Some("ws301.incomplete_multipart_policy_gap")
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
