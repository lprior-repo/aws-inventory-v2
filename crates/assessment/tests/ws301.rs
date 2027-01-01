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

use inventory_assessment::evidence::fact::EvidenceReference;
use inventory_assessment::prices::p01::{Currency, PriceDate};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::waste::ws301::{
    AgeQualifiedBytes, BillingTreatment, CheckId, Classification, CleanupGuidance, IntakeError,
    MultipartEvidence, MultipartUploadEvidence, NoBillingReason, NotAssessedReason, POLICY_TABLE,
    PolicyInput, PolicyOutput, ReportFinding, S3PriceContext, assess_all, assess_report,
    cleanup_guidance,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use std::fmt::Debug;
use std::sync::LazyLock;

const GIB: i128 = 1_073_741_824;
const THRESHOLD: i128 = 100;
const LOOKBACK_DAYS: i128 = 30;

fn qualified_bytes(bytes: i128) -> AgeQualifiedBytes {
    fixture_ok(
        AgeQualifiedBytes::from_uploads(
            &[MultipartUploadEvidence {
                upload_id: String::from("qualified-upload"),
                incomplete_part_bytes: bytes,
                age_days: LOOKBACK_DAYS,
            }],
            bytes,
            LOOKBACK_DAYS,
        )
        .map(|qualified| qualified.ok_or(NotAssessedReason::MissingAgeEvidence))
        .and_then(|qualified| qualified),
        "complete evidence yields an age-qualified total",
    )
}

fn abandoned_bucket() -> MultipartEvidence {
    MultipartEvidence {
        incomplete_part_bytes: 5 * GIB,
        age_qualified_bytes: Some(qualified_bytes(5 * GIB)),
        standard_storage: Some(true),
        has_abort_rule: Some(true),
        protection: None,
        incomplete_upload_count: Some(1),
        oldest_incomplete_upload_age_days: Some(45),
    }
}

fn policy_gap_bucket() -> MultipartEvidence {
    MultipartEvidence {
        incomplete_part_bytes: 0,
        age_qualified_bytes: None,
        standard_storage: Some(true),
        has_abort_rule: Some(false),
        protection: None,
        incomplete_upload_count: Some(1),
        oldest_incomplete_upload_age_days: Some(8),
    }
}

const CURRENT_PERIOD: &str = "2026-12";
const S3_STANDARD_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARD.MONTHLY":{"offerTermCode":"MONTHLY","sku":"S3STANDARD","effectiveDate":"2026-12-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3STANDARD.MONTHLY.MONTH":{"rateCode":"S3STANDARD.MONTHLY.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;

fn test_some<T>(value: Option<T>) -> T {
    assert!(value.is_some(), "expected fixture item to exist");
    match value {
        Some(present_value) => present_value,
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
        dimension_code: "S3STANDARD.MONTHLY.MONTH",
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
    let price = match &priced.billing {
        BillingTreatment::MonthlySavings { price, .. } => price,
        _ => std::process::abort(),
    };
    assert_eq!(price.monthly_rate_scaled, 230_000_000);
    assert_eq!(
        price.source_sha256,
        test_price_context().index.source_sha256()
    );
    assert!(matches!(
        &priced.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            price: next_price,
        } if next_price.region == &priced.resource.region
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
        &finding.billing,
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
            Some(true) => prop_assert!(findings.is_empty(), "an observed abort rule leaves no policy-gap finding"),
            Some(false) => {
                prop_assert_eq!(findings.len(), 1);
                let finding = test_some(findings.first());
                prop_assert_eq!(finding.check_id, CheckId::IncompleteMultipartPolicyGap);
                prop_assert_eq!(finding.check_id.as_str(), "ws301.incomplete_multipart_policy_gap");
                prop_assert_eq!(finding.resource, bucket());
                prop_assert_eq!(finding.evidence, "evidence-policy-rule-property");
                prop_assert_eq!(finding.observation.has_abort_rule, Some(false));
                prop_assert_eq!(
                    &finding.billing,
                    &BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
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
                    &finding.billing,
                    &BillingTreatment::NoBilling(NoBillingReason::Unassessed(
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
fn public_policy_gap_protection_blocks_guidance_and_recovers_through_consumers() {
    let evidence = "evidence-policy-gap-protection";
    let accepted_intake = assess_one(evidence, policy_gap_bucket());
    let accepted_output = only_output(&accepted_intake);
    assert_eq!(
        accepted_output.check_id,
        CheckId::IncompleteMultipartPolicyGap
    );
    assert_eq!(accepted_output.classification, Classification::PolicyGap);
    assert_eq!(accepted_output.cleanup_guidance, CleanupGuidance::Unknown);

    let accepted_report = report_one(evidence, policy_gap_bucket());
    assert_eq!(accepted_report.len(), 1);
    let accepted_finding = test_some(accepted_report.first());
    assert_eq!(
        accepted_finding.check_id,
        CheckId::IncompleteMultipartPolicyGap
    );
    assert_eq!(accepted_finding.cleanup_guidance, CleanupGuidance::Unknown);
    assert_eq!(
        accepted_finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
    );

    let protected_observation = MultipartEvidence {
        protection: Some(true),
        ..policy_gap_bucket()
    };
    let protected_intake = assess_one(evidence, protected_observation);
    assert_eq!(protected_intake.len(), 1);
    let protected_output = only_output(&protected_intake);
    assert_eq!(
        protected_output.check_id,
        CheckId::IncompleteMultipartPolicyGap
    );
    assert_eq!(protected_output.classification, Classification::PolicyGap);
    assert_eq!(protected_output.observation, protected_observation);
    assert_eq!(protected_output.cleanup_guidance, CleanupGuidance::Blocked);

    let protected_report = report_one(evidence, protected_observation);
    assert_eq!(protected_report.len(), 1);
    let protected_finding = test_some(protected_report.first());
    assert_eq!(
        protected_finding.check_id,
        CheckId::IncompleteMultipartPolicyGap
    );
    assert_eq!(protected_finding.observation, protected_observation);
    assert_eq!(protected_finding.cleanup_guidance, CleanupGuidance::Blocked);
    assert_eq!(
        protected_finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
    );

    let recovered_intake = assess_one(evidence, policy_gap_bucket());
    assert_eq!(recovered_intake, accepted_intake);
    let recovered_report = report_one(evidence, policy_gap_bucket());
    assert_eq!(recovered_report, accepted_report);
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
        &active_finding.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            ..
        }
    ));

    let mut incomplete = abandoned_bucket();
    incomplete.has_abort_rule = None;
    incomplete.age_qualified_bytes = None;
    let adverse = report_one("evidence-adverse", incomplete);
    assert_eq!(adverse.len(), 2);
    assert!(adverse.iter().all(|finding| {
        finding.resource == bucket()
            && finding.partition == Partition::Aws
            && finding.evidence == "evidence-adverse"
            && finding.evidence_reference == EvidenceReference::from_bytes([1; 32])
            && matches!(&finding.billing, BillingTreatment::NoBilling(_))
    }));
    assert_eq!(
        adverse
            .iter()
            .find(|finding| finding.check_id == CheckId::AbandonedMultipartBytes)
            .map(|finding| finding.billing.clone()),
        Some(BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingAgeEvidence
        )))
    );
    assert_eq!(
        adverse
            .iter()
            .find(|finding| finding.check_id == CheckId::IncompleteMultipartPolicyGap)
            .map(|finding| finding.billing.clone()),
        Some(BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingPolicyEvidence
        )))
    );
    assert!(
        adverse
            .iter()
            .all(|finding| { matches!(&finding.billing, BillingTreatment::NoBilling(_)) })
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
    assert_eq!(price.dimension_code, "S3STANDARD.MONTHLY.MONTH");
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
    assert_eq!(
        output.check_id.policy().aws_source,
        "offline per-upload multipart evidence and regional AWS Price List offer"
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
        "offline lifecycle-policy observation; no live S3 producer"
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
fn public_report_rejects_nonstandard_and_missing_storage_pricing() {
    let mut nonstandard = abandoned_bucket();
    nonstandard.standard_storage = Some(false);
    let rejected = fixture_ok(
        assess_report(
            &[input("evidence-nonstandard-storage", nonstandard)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "nonstandard storage cannot use the Standard rate",
    );
    assert!(rejected.is_empty());

    let mut unknown_class = abandoned_bucket();
    unknown_class.standard_storage = None;
    let unassessed = fixture_ok(
        assess_report(
            &[input("evidence-missing-storage-class", unknown_class)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "missing storage class remains unassessed",
    );
    assert_eq!(unassessed.len(), 1);
    let finding = test_some(unassessed.first());
    assert_eq!(finding.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(finding.evidence, "evidence-missing-storage-class");
    assert_eq!(
        finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingStorageClass
        ))
    );
    assert!(matches!(&finding.billing, BillingTreatment::NoBilling(_)));

    let recovered = report_one("evidence-storage-class-recovered", abandoned_bucket());
    assert_eq!(recovered.len(), 1);
    assert!(matches!(
        &test_some(recovered.first()).billing,
        BillingTreatment::MonthlySavings { .. }
    ));
}

#[test]
fn removing_the_age_field_yields_unknown_not_zero_no_savings() {
    let mut ev = abandoned_bucket();
    ev.age_qualified_bytes = None;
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
        age_qualified_bytes: Some(qualified_bytes(2 * GIB)),
        standard_storage: Some(true),
        has_abort_rule: Some(true),
        protection: None,
        incomplete_upload_count: Some(1),
        oldest_incomplete_upload_age_days: Some(45),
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
fn wrong_currency_and_future_effective_offer_are_not_assessed() {
    let mut wrong_currency = test_price_context();
    wrong_currency.currency = Currency::EUR;
    let wrong_currency_input = PolicyInput {
        price: Some(wrong_currency),
        ..input("evidence-wrong-currency", abandoned_bucket())
    };
    let outputs = fixture_ok(
        assess_all(
            &[wrong_currency_input],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "wrong currency is an explicit unpriced result",
    );
    assert_eq!(
        abandoned_classification(&outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::UnpricedCurrency
        ))
    );
    assert!(outputs.iter().all(|output| output.price.is_none()));

    let region = fixture_ok(
        inventory_core::inventory::Region::parse("us-east-1"),
        "valid region",
    );
    let future_offer = fixture_ok(
        String::from_utf8(S3_STANDARD_OFFER.to_vec()),
        "UTF-8 S3 offer fixture",
    )
    .replace(
        "\"effectiveDate\":\"2026-12-01T00:00:00Z\"",
        "\"effectiveDate\":\"2027-02-01T00:00:00Z\"",
    );
    let future_index = fixture_ok(
        ingest_offer_file(Partition::Aws, region.clone(), future_offer.as_bytes()),
        "future-effective S3 offer fixture",
    );
    let future = price_context_for_index(&future_index, &region);
    let policy_input = PolicyInput {
        price: Some(future),
        ..input("evidence-future-effective-offer", abandoned_bucket())
    };
    let next_outputs = fixture_ok(
        assess_all(&[policy_input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "future-effective offer is an explicit unpriced result",
    );
    assert_eq!(
        abandoned_classification(&next_outputs),
        Some(Classification::NotAssessed(
            NotAssessedReason::UnpricedEffectiveDate
        ))
    );
    assert!(next_outputs.iter().all(|output| output.price.is_none()));
}

#[test]
fn expired_rate_within_current_period_is_not_priced() {
    let expired_offer = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARD.MONTHLY":{"offerTermCode":"MONTHLY","sku":"S3STANDARD","effectiveDate":"2026-12-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3STANDARD.MONTHLY.MONTH":{"rateCode":"S3STANDARD.MONTHLY.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}},"S3STANDARD.LATER":{"offerTermCode":"LATER","sku":"S3STANDARD","effectiveDate":"2026-12-15T00:00:00Z","termAttributes":{},"priceDimensions":{"S3STANDARD.LATER.MONTH":{"rateCode":"S3STANDARD.LATER.MONTH","description":"Later Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.024"}}}}}}}}"#;
    let region = fixture_ok(
        inventory_core::inventory::Region::parse("us-east-1"),
        "valid region",
    );
    let index = fixture_ok(
        ingest_offer_file(Partition::Aws, region.clone(), expired_offer),
        "S3 offer with a later rate cutover",
    );
    let mut expired = price_context_for_index(&index, &region);
    expired.at = fixture_ok(PriceInstant::parse("2026-12-20T00:00:00Z"), "valid instant");
    let record = PolicyInput {
        price: Some(expired),
        ..input("evidence-expired-current-period-rate", abandoned_bucket())
    };
    let outputs = fixture_ok(
        assess_all(&[record], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "expired current-period rate is explicitly unpriced",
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
fn wrong_period_quote_is_not_priced() {
    let mut january = test_price_context();
    january.at = fixture_ok(PriceInstant::parse("2027-01-01T00:00:00Z"), "valid instant");
    let input = PolicyInput {
        price: Some(january),
        ..input("evidence-wrong-period-january", abandoned_bucket())
    };
    let outputs = fixture_ok(
        assess_all(&[input], CURRENT_PERIOD, LOOKBACK_DAYS, THRESHOLD),
        "mismatched period remains an explicit unpriced result",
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
fn price_instant_must_match_current_period_label() {
    let accepted_before = assess_one("evidence-period-mismatch", abandoned_bucket());
    assert_eq!(accepted_before.len(), 1);
    assert!(test_some(accepted_before.first()).price.is_some());

    let january_offer = br#"{"formatVersion":"v1.0","publicationDate":"2027-01-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARD.MONTHLY":{"offerTermCode":"MONTHLY","sku":"S3STANDARD","effectiveDate":"2027-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3STANDARD.MONTHLY.MONTH":{"rateCode":"S3STANDARD.MONTHLY.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;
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
        &first_finding.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            ..
        }
    ));

    let missing_age = MultipartEvidence {
        age_qualified_bytes: None,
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
    let uploads = [MultipartUploadEvidence {
        upload_id: String::from("young-upload"),
        incomplete_part_bytes: 5 * GIB,
        age_days: LOOKBACK_DAYS - 1,
    }];
    let qualified = fixture_ok(
        AgeQualifiedBytes::from_uploads(&uploads, 5 * GIB, LOOKBACK_DAYS),
        "complete young-upload evidence yields a zero qualified subtotal",
    );
    assert_eq!(
        qualified.map(|bytes| (bytes.bytes(), bytes.aggregate_bytes())),
        Some((0, 5 * GIB)),
    );
    let ev = MultipartEvidence {
        age_qualified_bytes: qualified,
        ..abandoned_bucket()
    };
    assert!(assess_one("evidence-too-young", ev).is_empty());
}

#[test]
fn public_intake_threshold_and_lookback_are_exact_on_both_sides() {
    let at_lookback = MultipartEvidence {
        age_qualified_bytes: Some(qualified_bytes(5 * GIB)),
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
            1_150_000_000,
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
            1_150_000_001,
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
    unknown.age_qualified_bytes = None;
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
    let next_outputs = assess_one("evidence-missing-rule", missing_rule);
    assert_eq!(
        next_outputs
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
    zero.age_qualified_bytes = Some(qualified_bytes(0));
    assert!(assess_one("evidence-zero", zero).is_empty());
}

#[test]
fn public_intake_protection_or_retention_blocks_guidance_not_the_priced_component() {
    let mut ev = abandoned_bucket();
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

    assert_eq!(
        assess_report(
            &[record, input("evidence-conflict", both)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        Err(IntakeError::ConflictingRecords)
    );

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
    let inner_other_resource = PolicyInput {
        resource: &other_resource,
        subject: "bucket-2",
        partition: Partition::Aws,
        ..record
    };
    let distinct = fixture_ok(
        assess_report(
            &[record, inner_other_resource],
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
fn age_qualification_sums_only_old_uploads_and_rejects_incomplete_aggregates() {
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&[], 0, LOOKBACK_DAYS),
        Ok(Some(qualified_bytes(0))),
        "a complete empty upload list establishes a zero qualified total",
    );
    let uploads = [
        MultipartUploadEvidence {
            upload_id: String::from("old-upload"),
            incomplete_part_bytes: 2 * GIB,
            age_days: 45,
        },
        MultipartUploadEvidence {
            upload_id: String::from("young-upload"),
            incomplete_part_bytes: 3 * GIB,
            age_days: 29,
        },
        MultipartUploadEvidence {
            upload_id: String::from("boundary-upload"),
            incomplete_part_bytes: GIB,
            age_days: 30,
        },
    ];
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&uploads, 6 * GIB, LOOKBACK_DAYS).map(|qualified| {
            qualified.map(|value| {
                (
                    value.bytes(),
                    value.aggregate_bytes(),
                    value.lookback_days(),
                )
            })
        }),
        Ok(Some((3 * GIB, 6 * GIB, LOOKBACK_DAYS)))
    );
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&uploads[..2], 6 * GIB, LOOKBACK_DAYS),
        Ok(None)
    );
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&uploads, 7 * GIB, LOOKBACK_DAYS),
        Ok(None),
        "a complete upload list that disagrees with the observed bucket total is not qualification evidence",
    );
    let duplicated_old = [
        MultipartUploadEvidence {
            upload_id: String::from("old-upload"),
            incomplete_part_bytes: 5 * GIB,
            age_days: 45,
        },
        MultipartUploadEvidence {
            upload_id: String::from("old-upload"),
            incomplete_part_bytes: 5 * GIB,
            age_days: 45,
        },
    ];
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&duplicated_old, 10 * GIB, LOOKBACK_DAYS),
        Ok(None),
        "a duplicated old upload cannot stand in for a distinct young upload",
    );
    let unidentified = [MultipartUploadEvidence {
        upload_id: String::new(),
        incomplete_part_bytes: 10 * GIB,
        age_days: 45,
    }];
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&unidentified, 10 * GIB, LOOKBACK_DAYS),
        Ok(None),
    );
    let duplicate_observation = MultipartEvidence {
        incomplete_part_bytes: 10 * GIB,
        age_qualified_bytes: None,
        ..abandoned_bucket()
    };
    let duplicate_output = only_output(&assess_one(
        "evidence-duplicate-upload",
        duplicate_observation,
    ));
    let recovered_output = only_output(&assess_one(
        "evidence-recovered-upload-after-reject",
        MultipartEvidence {
            age_qualified_bytes: Some(qualified_bytes(5 * GIB)),
            ..abandoned_bucket()
        },
    ));
    assert_eq!(
        recovered_output.classification,
        Classification::Priced {
            monthly_savings: 1_150_000_000,
        },
    );
    assert_eq!(
        duplicate_output.classification,
        Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
    );
    let overflow = [
        MultipartUploadEvidence {
            upload_id: String::from("overflow-large"),
            incomplete_part_bytes: i128::MAX,
            age_days: 30,
        },
        MultipartUploadEvidence {
            upload_id: String::from("overflow-small"),
            incomplete_part_bytes: 1,
            age_days: 30,
        },
    ];
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&overflow, i128::MAX, LOOKBACK_DAYS),
        Err(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn single_upload_age_and_aggregate_must_both_be_observed() {
    let upload = [MultipartUploadEvidence {
        upload_id: String::from("deployed-upload"),
        incomplete_part_bytes: 5 * GIB,
        age_days: LOOKBACK_DAYS,
    }];
    let qualified = fixture_ok(
        AgeQualifiedBytes::from_uploads(&upload, 5 * GIB, LOOKBACK_DAYS),
        "deployed upload fixture must be accepted",
    )
    .unwrap_or_else(|| std::process::abort());
    assert_eq!(qualified.bytes(), 5 * GIB);
    assert_eq!(qualified.aggregate_bytes(), 5 * GIB);
    assert_eq!(qualified.lookback_days(), LOOKBACK_DAYS);

    let observation = MultipartEvidence {
        incomplete_part_bytes: 5 * GIB,
        age_qualified_bytes: Some(qualified),
        ..abandoned_bucket()
    };
    let findings = report_one("evidence-single-upload", observation);
    assert_eq!(findings.len(), 1);
    let finding = test_some(findings.first());
    assert_eq!(finding.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(finding.evidence, "evidence-single-upload");
    assert!(matches!(
        &finding.billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            ..
        }
    ));

    let rejected = MultipartEvidence {
        age_qualified_bytes: None,
        ..observation
    };
    let rejected_output = only_output(&assess_one("evidence-missing-age-after-success", rejected));
    assert_eq!(
        rejected_output.classification,
        Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
    );
    assert_eq!(rejected_output.price, None);

    assert_eq!(
        AgeQualifiedBytes::from_uploads(&upload, 6 * GIB, LOOKBACK_DAYS),
        Ok(None)
    );
    assert_eq!(
        AgeQualifiedBytes::from_uploads(&upload[..0], 5 * GIB, LOOKBACK_DAYS),
        Ok(None)
    );
}

#[test]
fn report_prices_only_the_age_qualified_sum_of_a_mixed_bucket() {
    let uploads = [
        MultipartUploadEvidence {
            upload_id: String::from("old-5-gib"),
            incomplete_part_bytes: 5 * GIB,
            age_days: 45,
        },
        MultipartUploadEvidence {
            upload_id: String::from("young-3-gib"),
            incomplete_part_bytes: 3 * GIB,
            age_days: 12,
        },
    ];
    let qualification = fixture_ok(
        AgeQualifiedBytes::from_uploads(&uploads, 8 * GIB, LOOKBACK_DAYS)
            .and_then(|qualified| qualified.ok_or(NotAssessedReason::MissingAgeEvidence)),
        "per-upload ages identify only the qualifying bytes",
    );
    let observation = MultipartEvidence {
        incomplete_part_bytes: 8 * GIB,
        age_qualified_bytes: Some(qualification),
        ..abandoned_bucket()
    };
    let findings = fixture_ok(
        assess_report(
            &[input("evidence-qualified-subtotal", observation)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "qualified subset produces one priced component",
    );
    assert_eq!(findings.len(), 1);
    assert!(matches!(
        &test_some(findings.first()).billing,
        BillingTreatment::MonthlySavings {
            amount: 1_150_000_000,
            ..
        }
    ));
}

#[test]
fn qualified_subtotal_cannot_be_reused_with_a_different_observed_total() {
    let observation = MultipartEvidence {
        incomplete_part_bytes: 6 * GIB,
        age_qualified_bytes: Some(qualified_bytes(5 * GIB)),
        ..abandoned_bucket()
    };
    let findings = fixture_ok(
        assess_report(
            &[input("evidence-mismatched-total", observation)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "qualified evidence is bound to the aggregate from which it was derived",
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(
        test_some(findings.first()).billing.clone(),
        BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::InvalidQuantity
        ))
    );
}

#[test]
fn mismatched_qualification_lookback_is_not_assessed_or_priced() {
    let observation = MultipartEvidence {
        age_qualified_bytes: Some(qualified_bytes(5 * GIB)),
        ..abandoned_bucket()
    };
    let findings = fixture_ok(
        assess_report(
            &[input("evidence-mismatched-lookback", observation)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS + 1,
            THRESHOLD,
        ),
        "mismatched lookback evidence remains unpriced",
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(
        test_some(findings.first()).billing.clone(),
        BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingAgeEvidence
        ))
    );
}

#[test]
fn aggregate_only_mixed_age_observation_never_reaches_a_savings_finding() {
    let aggregate = 6 * GIB;
    let mixed = MultipartEvidence {
        incomplete_part_bytes: aggregate,
        age_qualified_bytes: None,
        ..abandoned_bucket()
    };
    let findings = fixture_ok(
        assess_report(
            &[input("evidence-mixed-age-aggregate-only", mixed)],
            CURRENT_PERIOD,
            LOOKBACK_DAYS,
            THRESHOLD,
        ),
        "aggregate-only mixed-age input remains assessable without claiming savings",
    );
    let finding = test_some(findings.first());
    assert_eq!(findings.len(), 1);
    assert_eq!(finding.check_id, CheckId::AbandonedMultipartBytes);
    assert_eq!(
        finding.billing,
        BillingTreatment::NoBilling(NoBillingReason::Unassessed(
            NotAssessedReason::MissingAgeEvidence
        ))
    );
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
    let abandoned = &POLICY_TABLE[0];
    assert_eq!(abandoned.eligible_kind, "AWS::S3::Bucket");
    assert_eq!(
        abandoned.aws_source,
        "offline per-upload multipart evidence and regional AWS Price List offer"
    );
    assert_eq!(
        abandoned.units,
        "incomplete bytes; whole GiB-month; USD scaled by 10^10 per month"
    );
    assert_eq!(
        abandoned.evidenced_signal,
        "positive age-qualified incomplete bytes in Standard storage class"
    );
    assert_eq!(
        abandoned.threshold,
        "price only when monthly delta is positive and >= configured threshold (10^-10 USD)"
    );
    assert_eq!(
        abandoned.lookback,
        "sum only uploads with age_days >= configured lookback_days; missing per-upload evidence is not assessed"
    );
    assert_eq!(
        abandoned.exclusions,
        "zero qualified bytes are not eligible; mixed-age aggregate without per-upload amounts is not assessed"
    );
    assert_eq!(
        abandoned.remediation,
        "review then abort abandoned parts; add an AbortIncompleteMultipartUpload rule"
    );

    let policy_gap = &POLICY_TABLE[1];
    assert_eq!(policy_gap.eligible_kind, "AWS::S3::Bucket");
    assert_eq!(
        policy_gap.aws_source,
        "offline lifecycle-policy observation; no live S3 producer"
    );
    assert_eq!(
        policy_gap.units,
        "has_abort_rule Boolean; hygiene only, with no billing units"
    );
    assert_eq!(
        policy_gap.evidenced_signal,
        "has_abort_rule == Some(false) and an incomplete upload older than 7 days"
    );
    assert_eq!(
        policy_gap.threshold,
        "not applicable; never produces a priced component"
    );
    assert_eq!(
        policy_gap.lookback,
        "oldest incomplete upload age_days > 7 (exactly 7 is not older); no incomplete upload is not eligible"
    );
    assert_eq!(
        policy_gap.exclusions,
        "an observed abort rule is not eligible; unknown lifecycle evidence or missing or truncated upload-age evidence is not assessed"
    );
    assert_eq!(
        policy_gap.remediation,
        "add AbortIncompleteMultipartUpload after protection and retention review"
    );
}
