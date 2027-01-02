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

use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, Finding, FindingLog, NextAction, ReasonCode, StableId,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, encode_savings_csv,
    rows as savings_rows,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::ws302::{
    Assessment, AssessmentOutcome, BucketEvidence, BucketProtection, CheckId, NotAssessedReason,
    PolicyFinding, PolicyFindingReportError, PolicyObservationInput, S3Rates, UnpricedReason,
    VersioningState, assess, assess_observation, policy_for, project_policy_findings,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const RULE_VERSION: &[u8] = b"1";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;

#[derive(Debug)]
pub struct TestAssertionError(pub String);

impl std::fmt::Display for TestAssertionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for TestAssertionError {}

type PublishedUnpriced = (
    PolicyFinding,
    String,
    Vec<u8>,
    EvidenceReference,
    StableId,
    StableId,
    EvidenceReference,
    u64,
    AssessmentOutcome,
);

type PublishResult = Result<PublishedUnpriced, Box<dyn Error>>;

#[macro_export]
macro_rules! result_assert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(Box::new($crate::TestAssertionError(format!(
                "assertion failed: left = {left:?}, right = {right:?}"
            ))));
        }
    }};
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(Box::new($crate::TestAssertionError(format!($($arg)+))));
        }
    }};
}

#[macro_export]
macro_rules! result_assert_ne {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left == right {
            return Err(Box::new($crate::TestAssertionError(format!(
                "assertion unexpectedly equal: {left:?}"
            ))));
        }
    }};
}

#[macro_export]
macro_rules! result_assert {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(Box::new($crate::TestAssertionError(concat!(
                "assertion failed: ",
                stringify!($condition)
            ).to_owned())));
        }
    };
    ($condition:expr, $($arg:tt)+) => {
        if !$condition {
            return Err(Box::new($crate::TestAssertionError(format!($($arg)+))));
        }
    };
}

fn ensure_equal<T: std::fmt::Debug + PartialEq>(
    left: T,
    right: T,
    expression: &str,
) -> Result<(), TestAssertionError> {
    if left == right {
        Ok(())
    } else {
        Err(TestAssertionError(format!(
            "assertion failed for {expression}: left = {left:?}, right = {right:?}"
        )))
    }
}

fn ensure(condition: bool, expression: &str) -> Result<(), TestAssertionError> {
    if condition {
        Ok(())
    } else {
        Err(TestAssertionError(format!(
            "assertion failed: {expression}"
        )))
    }
}

fn period_reference(period: u64) -> Result<EvidenceReference, std::num::TryFromIntError> {
    u8::try_from(period % 256).map(|byte| EvidenceReference::from_bytes([byte; 32]))
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse("versioned-archive")?,
    })
}

fn stale_evidence() -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        version_listing_complete: Some(true),
        noncurrent_gib: Some(100),
        age_qualified_noncurrent_gib: None,
        oldest_noncurrent_age_days: Some(95),
        expired_delete_marker_count: None,
        individually_qualified_expired_delete_marker_count: None,
        expired_marker_lifecycle_enabled: None,
        expired_marker_cleanup_action_enabled: None,
        expired_markers_are_current: None,
        no_remaining_object_versions: None,
    }
}

fn marker_evidence() -> BucketEvidence {
    BucketEvidence {
        versioning: VersioningState::Enabled,
        protection: BucketProtection::Unprotected,
        version_listing_complete: Some(true),
        noncurrent_gib: None,
        age_qualified_noncurrent_gib: None,
        oldest_noncurrent_age_days: None,
        expired_delete_marker_count: Some(1),
        individually_qualified_expired_delete_marker_count: Some(1),
        expired_marker_lifecycle_enabled: Some(true),
        expired_marker_cleanup_action_enabled: Some(true),
        expired_markers_are_current: Some(true),
        no_remaining_object_versions: Some(true),
    }
}

fn stale_at_age(age: Option<i128>, protection: BucketProtection) -> BucketEvidence {
    BucketEvidence {
        protection,
        oldest_noncurrent_age_days: age,
        ..stale_evidence()
    }
}

fn markers_at_count(
    count: Option<i128>,
    lifecycle: Option<bool>,
    protection: BucketProtection,
) -> BucketEvidence {
    BucketEvidence {
        protection,
        expired_delete_marker_count: count,
        individually_qualified_expired_delete_marker_count: count,
        expired_marker_lifecycle_enabled: lifecycle,
        expired_marker_cleanup_action_enabled: lifecycle,
        ..marker_evidence()
    }
}

fn assessment(check: CheckId, evidence: BucketEvidence) -> Assessment {
    assess(check, evidence, S3Rates::unresolved())
}

fn publish_unpriced(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &ResourceKey,
    period: u64,
) -> PublishResult {
    let mut scope = b"aws/".to_vec();
    scope.extend_from_slice(resource.account.as_str().as_bytes());
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)?;
    publish_unpriced_with_context(check, evidence, resource, period, context)
}

fn publish_unpriced_with_context(
    check: CheckId,
    evidence: BucketEvidence,
    resource: &ResourceKey,
    period: u64,
    context: EvidenceContext,
) -> PublishResult {
    let policy_result = assess_observation(PolicyObservationInput {
        check,
        evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_reference: period_reference(period)?,
        period,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    let published_assessment = policy_result.assessment();
    ensure_equal(
        published_assessment.remediation,
        None,
        "published remediation",
    )?;
    let mut log = FindingLog::new();
    ensure_equal(
        log.record(policy_result.finding())?,
        DedupOutcome::Added,
        "initial finding insertion",
    )?;
    ensure(
        matches!(
            log.record(policy_result.finding())?,
            DedupOutcome::Duplicate { .. }
        ),
        "duplicate finding is deduplicated",
    )?;
    ensure_equal(log.entries().len(), 1, "deduplicated finding count")?;
    let findings: Vec<&Finding> = log.entries().iter().collect();
    let bindings: Vec<FindingResourceBinding<'_>> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(finding, resource))
        .collect();
    let source = policy_for(check).aws_source.as_bytes();
    let links = [(resource, source)];
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        false,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: published_assessment.id,
            status: SectionStatus::Unavailable,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let finding_view = view
        .sections()
        .iter()
        .flat_map(|section| section.findings())
        .next()
        .ok_or_else(|| std::io::Error::other("published WS302 evidence should have a finding"))?;
    let finding_rule_id = finding_view.finding().rule_id().to_vec();
    let finding_id = finding_view.stable_id();
    ensure_equal(
        finding_view.finding(),
        policy_result.finding(),
        "published finding equality",
    )?;
    ensure_equal(
        finding_view.finding().rule_id(),
        published_assessment.id.as_bytes(),
        "published finding rule identifier",
    )?;
    ensure_equal(
        finding_view.finding().subject_key(),
        resource.id.as_str().as_bytes(),
        "published finding subject",
    )?;
    ensure_equal(
        finding_view.finding().period(),
        period,
        "published finding period",
    )?;
    ensure_equal(
        finding_view.finding().evidence_source(),
        policy_for(check).aws_source.as_bytes(),
        "published finding evidence source",
    )?;
    let (expected_coverage, expected_reason, expected_basis) = match published_assessment.outcome {
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate | NotAssessedReason::MissingMarkerRate,
        )) if context.eligibility() == Eligibility::Eligible
            && matches!(
                context.scope(),
                inventory_assessment::evidence::fact::ResourceScope::Known(_)
            ) =>
        {
            (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 },
            )
        }
        _ => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
    };
    if finding_view.finding().envelope().amount_basis() != expected_basis {
        return Err(Box::new(TestAssertionError(format!(
            "published envelope basis mismatch: actual {:?}, expected {expected_basis:?}",
            finding_view.finding().envelope().amount_basis()
        ))));
    }
    if finding_view.finding().envelope().coverage_class() != expected_coverage {
        return Err(Box::new(TestAssertionError(format!(
            "published envelope coverage mismatch: actual {:?}, expected {expected_coverage:?}",
            finding_view.finding().envelope().coverage_class()
        ))));
    }
    if finding_view.finding().envelope().reason_code() != expected_reason {
        return Err(Box::new(TestAssertionError(format!(
            "published envelope reason mismatch: actual {:?}, expected {expected_reason:?}",
            finding_view.finding().envelope().reason_code()
        ))));
    }
    let expected_action = match context.scope() {
        inventory_assessment::evidence::fact::ResourceScope::Known(_) => NextAction::CollectMissing,
        inventory_assessment::evidence::fact::ResourceScope::Unknown => NextAction::ResolveScope,
    };
    ensure_equal(
        finding_view.finding().envelope().next_action(),
        expected_action,
        "unpriced report next action",
    )?;
    ensure_equal(policy_result.assessment().check, check, "assessment check")?;
    ensure_equal(
        policy_result.assessment().evidence,
        evidence,
        "assessment evidence",
    )?;
    ensure_equal(
        policy_result.assessment().id,
        published_assessment.id,
        "assessment identifier",
    )?;
    let evidence_reference = finding_view
        .finding()
        .selected_provenance()
        .evidence_reference();
    let recommendation =
        SavingsRecommendationInput::new(*finding_view, None, "USD", BillingPeriod::Monthly)?;
    ensure_equal(
        recommendation.finding_id(),
        finding_view.stable_id(),
        "recommendation finding identifier",
    )?;
    ensure_equal(
        recommendation.evidence_reference(),
        evidence_reference,
        "recommendation evidence reference",
    )?;
    ensure_equal(
        recommendation.evidence_period(),
        period,
        "recommendation period",
    )?;
    ensure(
        recommendation.amount().is_none(),
        "unpriced recommendation has no amount",
    )?;
    let recommendations = [recommendation];
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent(),
    )?;
    let redacted_accounts = [AccountId::parse(resource.account.as_str())?];
    let redacted_with_consent = share_view(
        &view,
        &RedactionPolicy::new(&redacted_accounts, &resources, &contacts).with_cost_consent(),
    )?;
    let redacted_with_consent_csv =
        encode_savings_csv(&view, &redacted_with_consent, &recommendations)?;
    ensure(
        redacted_with_consent_csv == format!("{SAVINGS_CSV_HEADER},,USD,monthly,unknown\r\n"),
        "configured account redaction survives cost consent",
    )?;
    let redacted_without_consent = share_view(
        &view,
        &RedactionPolicy::new(&redacted_accounts, &resources, &contacts),
    )?;
    let redacted_without_consent_csv =
        encode_savings_csv(&view, &redacted_without_consent, &recommendations)?;
    ensure(
        redacted_without_consent_csv == format!("{SAVINGS_CSV_HEADER},,USD,monthly,unknown\r\n"),
        "configured account redaction without cost consent",
    )?;
    if published_assessment.outcome == AssessmentOutcome::Unpriced(UnpricedReason::NotEligible) {
        ensure(
            matches!(
                project_policy_findings(&view, &safe, &[policy_result]),
                Err(PolicyFindingReportError::IneligibleFinding)
            ),
            "ineligible finding rejected by report projection",
        )?;
        return Err(Box::new(PolicyFindingReportError::IneligibleFinding));
    }
    if published_assessment.outcome != AssessmentOutcome::Unpriced(UnpricedReason::NotEligible) {
        let incomplete_evidence = match check {
            CheckId::StaleNoncurrentVersions => BucketEvidence {
                oldest_noncurrent_age_days: None,
                ..evidence
            },
            CheckId::ExpiredDeleteMarkers => BucketEvidence {
                expired_delete_marker_count: None,
                individually_qualified_expired_delete_marker_count: None,
                ..evidence
            },
        };
        let adverse_result = assess_observation(PolicyObservationInput {
            check,
            evidence: incomplete_evidence,
            rates: S3Rates::unresolved(),
            rule_version: RULE_VERSION,
            subject_key: resource.id.as_str().as_bytes(),
            evidence_reference: period_reference(
                period
                    .checked_add(2)
                    .ok_or_else(|| std::io::Error::other("adverse evidence period overflow"))?,
            )?,
            period: period
                .checked_add(2)
                .ok_or_else(|| std::io::Error::other("adverse evidence period overflow"))?,
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            observed_at_ms: OBSERVED_AT_MS
                .checked_add(2)
                .ok_or_else(|| std::io::Error::other("adverse observation time overflow"))?,
            confidence_permille: 1000,
        })?;
        ensure(
            matches!(
                project_policy_findings(&view, &safe, &[adverse_result]),
                Err(PolicyFindingReportError::FindingNotInView)
            ),
            "adverse finding not present in original view",
        )?;

        let counterexample = match check {
            CheckId::StaleNoncurrentVersions => BucketEvidence {
                versioning: VersioningState::Suspended,
                ..evidence
            },
            CheckId::ExpiredDeleteMarkers => BucketEvidence {
                versioning: VersioningState::Unversioned,
                ..evidence
            },
        };
        let rejected = assess_observation(PolicyObservationInput {
            check,
            evidence: counterexample,
            rates: S3Rates::unresolved(),
            rule_version: RULE_VERSION,
            subject_key: resource.id.as_str().as_bytes(),
            evidence_reference: period_reference(
                period
                    .checked_add(1)
                    .ok_or_else(|| std::io::Error::other("counterexample period overflow"))?,
            )?,
            period: period
                .checked_add(1)
                .ok_or_else(|| std::io::Error::other("counterexample period overflow"))?,
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            observed_at_ms: OBSERVED_AT_MS
                .checked_add(1)
                .ok_or_else(|| std::io::Error::other("counterexample observation time overflow"))?,
            confidence_permille: 1000,
        })?;
        ensure(
            matches!(
                project_policy_findings(&view, &safe, &[rejected]),
                Err(PolicyFindingReportError::IneligibleFinding)
            ),
            "ineligible finding rejected from report projection",
        )?;
        ensure(
            matches!(
                project_policy_findings(&view, &safe, &[policy_result, rejected]),
                Err(PolicyFindingReportError::IneligibleFinding)
            ),
            "mixed ineligible finding rejected from report projection",
        )?;
    }
    let duplicate_policy_findings = [policy_result, policy_result];
    let duplicate_projection = project_policy_findings(&view, &safe, &duplicate_policy_findings)?;
    ensure_equal(
        duplicate_projection.rows().len(),
        1,
        "deduplicated report row count",
    )?;
    let policy_findings = [policy_result];
    let policy_projection = project_policy_findings(&view, &safe, &policy_findings)?;
    ensure_equal(policy_projection.rows().len(), 1, "policy report row count")?;
    let projected_row = policy_projection
        .rows()
        .first()
        .ok_or("typed WS302 result missing from public report projection")?;
    ensure_equal(
        projected_row.policy_finding(),
        &policy_result,
        "projected policy finding",
    )?;
    let projected_outcome = projected_row.policy_finding().assessment().outcome;
    ensure_equal(
        projected_row.row().period(),
        Some(period),
        "projected finding period",
    )?;
    ensure_equal(
        projected_row.row().amount_basis(),
        Some(match expected_basis {
            AmountBasis::Absent => "absent",
            AmountBasis::KnownZero => "known_zero",
            AmountBasis::Gross { .. } => "gross",
            AmountBasis::Incremental { .. } => "incremental",
            AmountBasis::Uncertain { .. } => "uncertain",
        }),
        "projected report amount basis",
    )?;
    ensure_equal(
        projected_row
            .policy_finding()
            .finding()
            .envelope()
            .amount_basis(),
        expected_basis,
        "projected report envelope basis",
    )?;
    ensure(
        projected_row.row().resource_matches(resource),
        "projected report resource",
    )?;
    let row = savings_rows(&view, &safe, &recommendations)?
        .next()
        .ok_or_else(|| {
            std::io::Error::other("published unpriced evidence should bind a savings row")
        })?;
    let recommendation_id = row.finding_id();
    let recommendation_evidence = row.evidence_reference();
    let recommendation_period = row.evidence_period();
    ensure(row.amount().is_none(), "unpriced savings row has no amount")?;
    ensure_equal(
        recommendation_id,
        recommendation.finding_id(),
        "recommendation finding",
    )?;
    ensure_equal(
        recommendation_evidence,
        evidence_reference,
        "recommendation evidence reference",
    )?;
    ensure_equal(
        recommendation_period,
        period,
        "recommendation evidence period",
    )?;
    Ok((
        policy_result,
        encode_savings_csv(&view, &safe, &recommendations)?,
        finding_rule_id,
        evidence_reference,
        finding_id,
        recommendation_id,
        recommendation_evidence,
        recommendation_period,
        projected_outcome,
    ))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        rng_seed: RngSeed::Fixed(0xA1_30_02),
        ..ProptestConfig::default()
    })]
    #[test]
    fn bounded_policy_evidence_keeps_id_and_outcome_through_consumer(
        marker_check in any::<bool>(),
        stale_age_present in any::<bool>(),
        stale_age in 88i128..=96,
        stale_gib in 0i128..=2,
        marker_count in 0i128..=2,
        marker_lifecycle in any::<Option<bool>>(),
    ) {
        let (check, evidence, expected) = if marker_check {
            let evidence = markers_at_count(
                Some(marker_count),
                marker_lifecycle,
                BucketProtection::Unprotected,
            );
            let expected = match marker_lifecycle {
                None => UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerLifecycle),
                Some(false) => UnpricedReason::NotEligible,
                Some(true) if marker_count < 1 => UnpricedReason::NotEligible,
                Some(true) => UnpricedReason::NotAssessed(NotAssessedReason::MissingMarkerRate),
            };
            (CheckId::ExpiredDeleteMarkers, evidence, expected)
        } else {
            let evidence = stale_at_age(
                stale_age_present.then_some(stale_age),
                BucketProtection::Unprotected,
            );
            let expected = if !stale_age_present {
                UnpricedReason::NotAssessed(NotAssessedReason::MissingNoncurrentAge)
            } else if stale_age < 91 || stale_gib < 1 {
                UnpricedReason::NotEligible
            } else {
                UnpricedReason::NotAssessed(NotAssessedReason::MissingStaleRate)
            };
            let inner_evidence = BucketEvidence {
                noncurrent_gib: Some(stale_gib),
                age_qualified_noncurrent_gib: Some(stale_gib),
                ..evidence
            };
            (CheckId::StaleNoncurrentVersions, inner_evidence, expected)
        };

        let expected_id = match check {
            CheckId::StaleNoncurrentVersions => "ws302.stale_noncurrent_versions",
            CheckId::ExpiredDeleteMarkers => "ws302.expired_delete_markers",
        };
        let assessed = assessment(check, evidence);
        prop_assert_eq!(assessed.check, check);
        prop_assert_eq!(assessed.id, expected_id);
        prop_assert_eq!(assessed.evidence, evidence);
        prop_assert_eq!(assessed.outcome, AssessmentOutcome::Unpriced(expected));
        prop_assert_eq!(assessed.remediation, None);

        let report = publish_unpriced(check, evidence, &resource_key().map_err(|error| {
            TestCaseError::fail(error.to_string())
        })?, 91);
        if expected == UnpricedReason::NotEligible {
            prop_assert!(matches!(
                report,
                Err(error)
                    if error.downcast_ref::<PolicyFindingReportError>()
                        == Some(&PolicyFindingReportError::IneligibleFinding)
            ));
        } else {
            let (policy_result, ..) = report.map_err(|error| {
                TestCaseError::fail(error.to_string())
            })?;
            prop_assert_eq!(policy_result.assessment().check, check);
            prop_assert_eq!(policy_result.assessment().id, expected_id);
            prop_assert_eq!(policy_result.assessment().evidence, evidence);
            prop_assert_eq!(
                policy_result.assessment().outcome,
                AssessmentOutcome::Unpriced(expected)
            );
            prop_assert_eq!(policy_result.finding().rule_id(), expected_id.as_bytes());
            prop_assert_eq!(policy_result.finding().period(), 91);
        }
    }
}

#[test]
fn stale_age_qualified_examples_retain_expected_threshold() -> Result<(), Box<dyn Error>> {
    for age in 92..=96 {
        let evidence = BucketEvidence {
            age_qualified_noncurrent_gib: Some(1),
            oldest_noncurrent_age_days: Some(age),
            ..stale_evidence()
        };
        result_assert_eq!(
            assessment(CheckId::StaleNoncurrentVersions, evidence).outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                NotAssessedReason::MissingStaleRate
            ))
        );
    }
    Ok(())
}

#[test]
fn stale_noncurrent_deployed_example_is_unpriced_without_s3_catalog_rate()
-> Result<(), Box<dyn Error>> {
    let complete_stale_evidence = BucketEvidence {
        age_qualified_noncurrent_gib: Some(100),
        oldest_noncurrent_age_days: Some(95),
        ..stale_evidence()
    };
    let incomplete_stale_evidence = stale_evidence();
    result_assert_eq!(
        assessment(CheckId::StaleNoncurrentVersions, incomplete_stale_evidence).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingAgeQualifiedNoncurrentGib
        ))
    );
    let near_threshold_ages = [92, 93, 94, 95, 96];
    for age in near_threshold_ages {
        let evidence = BucketEvidence {
            age_qualified_noncurrent_gib: Some(1),
            oldest_noncurrent_age_days: Some(age),
            ..stale_evidence()
        };
        result_assert_eq!(
            assessment(CheckId::StaleNoncurrentVersions, evidence).outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                NotAssessedReason::MissingStaleRate
            ))
        );
    }
    let result = assessment(CheckId::StaleNoncurrentVersions, complete_stale_evidence);
    ensure_equal(
        result.id,
        "ws302.stale_noncurrent_versions",
        "assessment ID",
    )?;
    result_assert_eq!(result.evidence, complete_stale_evidence);
    result_assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    for age in [92, 96] {
        let evidence = BucketEvidence {
            age_qualified_noncurrent_gib: Some(1),
            oldest_noncurrent_age_days: Some(age),
            ..stale_evidence()
        };
        let next_result = assessment(CheckId::StaleNoncurrentVersions, evidence);
        ensure_equal(
            next_result.outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                NotAssessedReason::MissingStaleRate,
            )),
            "stale evidence past lookback retains missing-rate outcome",
        )?;
    }
    result_assert_eq!(result.remediation, None);
    let missing_age_evidence = BucketEvidence {
        oldest_noncurrent_age_days: None,
        ..complete_stale_evidence
    };
    let missing_age = assess_observation(PolicyObservationInput {
        check: CheckId::StaleNoncurrentVersions,
        evidence: missing_age_evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: b"versioned-archive",
        evidence_reference: EvidenceReference::from_bytes([16; 32]),
        period: 16,
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    result_assert_eq!(
        missing_age.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingNoncurrentAge
        ))
    );
    result_assert_eq!(missing_age.assessment().evidence.noncurrent_gib, Some(100));
    result_assert_eq!(
        missing_age.finding().rule_id(),
        b"ws302.stale_noncurrent_versions"
    );
    result_assert_eq!(missing_age.finding().subject_key(), b"versioned-archive");
    result_assert_eq!(missing_age.finding().period(), 16);
    let (missing_age_report, _, _, _, _, _, _, _, projected_missing_age) = publish_unpriced(
        CheckId::StaleNoncurrentVersions,
        missing_age_evidence,
        &resource_key()?,
        16,
    )?;
    result_assert_eq!(
        projected_missing_age,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingNoncurrentAge
        ))
    );
    result_assert_eq!(
        missing_age_report.assessment().outcome,
        projected_missing_age
    );
    result_assert_eq!(
        missing_age_report.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    let incomplete_stale = assessment(CheckId::StaleNoncurrentVersions, stale_evidence());
    result_assert_eq!(
        incomplete_stale.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingAgeQualifiedNoncurrentGib
        ))
    );
    for protection in [
        BucketProtection::ObjectLockEnabled,
        BucketProtection::LegalHoldActive,
        BucketProtection::RestoreInProgress,
    ] {
        let protected = assess(
            CheckId::StaleNoncurrentVersions,
            BucketEvidence {
                protection,
                ..stale_evidence()
            },
            S3Rates::unresolved(),
        );
        result_assert_eq!(protected.id, result.id);
        result_assert_eq!(protected.evidence.protection, protection);
        result_assert_eq!(
            protected.outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
        );
        result_assert_eq!(protected.remediation, None);
    }

    let (
        policy_result,
        csv,
        finding_rule_id,
        evidence_reference,
        finding_id,
        recommendation_id,
        recommendation_evidence,
        recommendation_period,
        projected_outcome,
    ) = publish_unpriced(
        CheckId::StaleNoncurrentVersions,
        complete_stale_evidence,
        &resource_key()?,
        17,
    )?;
    result_assert_eq!(
        policy_result.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    result_assert_eq!(
        projected_outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingStaleRate
        ))
    );
    result_assert_eq!(policy_result.assessment().id, result.id);
    result_assert_eq!(policy_result.assessment().evidence, complete_stale_evidence);
    result_assert_eq!(finding_rule_id, result.id.as_bytes());
    result_assert_eq!(policy_result.finding().rule_id(), result.id.as_bytes());
    result_assert_eq!(policy_result.finding().subject_key(), b"versioned-archive");
    result_assert_eq!(
        policy_result.finding().evidence_source(),
        b"s3:GetBucketVersioning+s3:ListObjectVersions"
    );
    result_assert_eq!(policy_result.finding().period(), 17);
    result_assert_eq!(
        policy_result
            .finding()
            .selected_provenance()
            .evidence_reference(),
        EvidenceReference::from_bytes([17; 32])
    );
    result_assert_eq!(
        policy_result.finding().envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    result_assert_eq!(evidence_reference, EvidenceReference::from_bytes([17; 32]));
    result_assert_eq!(recommendation_id, finding_id);
    result_assert_eq!(recommendation_evidence, evidence_reference);
    result_assert_eq!(recommendation_period, 17);
    result_assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn marker_policy_uses_individually_qualified_count_not_bucket_flags() -> Result<(), Box<dyn Error>>
{
    let evidence = BucketEvidence {
        expired_delete_marker_count: Some(2500),
        individually_qualified_expired_delete_marker_count: Some(1),
        expired_marker_cleanup_action_enabled: Some(true),
        expired_markers_are_current: Some(true),
        no_remaining_object_versions: Some(true),
        ..marker_evidence()
    };
    let result = assessment(CheckId::ExpiredDeleteMarkers, evidence);
    result_assert_eq!(result.evidence, evidence);
    result_assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    let insufficient = BucketEvidence {
        individually_qualified_expired_delete_marker_count: Some(0),
        ..evidence
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, insufficient).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    let aggregate_only = BucketEvidence {
        individually_qualified_expired_delete_marker_count: None,
        ..evidence
    };
    let above_total = BucketEvidence {
        individually_qualified_expired_delete_marker_count: Some(2501),
        ..evidence
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, above_total).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, aggregate_only).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerCount
        ))
    );
    let inconsistent = BucketEvidence {
        individually_qualified_expired_delete_marker_count: Some(2501),
        ..evidence
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, inconsistent).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::InvalidQuantity
        ))
    );
    Ok(())
}

#[test]
fn expired_markers_deployed_example_is_unpriced_without_s3_catalog_rate()
-> Result<(), Box<dyn Error>> {
    let result = assessment(CheckId::ExpiredDeleteMarkers, marker_evidence());
    result_assert_eq!(result.id, "ws302.expired_delete_markers");
    result_assert_eq!(result.evidence, marker_evidence());
    result_assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    result_assert_eq!(result.remediation, None);

    let (
        policy_result,
        csv,
        finding_rule_id,
        evidence_reference,
        finding_id,
        recommendation_id,
        recommendation_evidence,
        recommendation_period,
        projected_outcome,
    ) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        marker_evidence(),
        &resource_key()?,
        18,
    )?;
    result_assert_eq!(
        policy_result.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    result_assert_eq!(
        projected_outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    result_assert_eq!(policy_result.assessment().id, result.id);
    result_assert_eq!(policy_result.assessment().evidence, marker_evidence());
    result_assert_eq!(finding_rule_id, result.id.as_bytes());
    result_assert_eq!(policy_result.finding().rule_id(), result.id.as_bytes());
    result_assert_eq!(policy_result.finding().subject_key(), b"versioned-archive");
    result_assert_eq!(
        policy_result.finding().evidence_source(),
        b"s3:GetBucketVersioning+s3:ListObjectVersions+s3:GetLifecycleConfiguration"
    );
    result_assert_eq!(policy_result.finding().period(), 18);
    result_assert_eq!(
        policy_result
            .finding()
            .selected_provenance()
            .evidence_reference(),
        EvidenceReference::from_bytes([18; 32])
    );
    result_assert_eq!(
        policy_result.finding().envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    result_assert_eq!(evidence_reference, EvidenceReference::from_bytes([18; 32]));
    result_assert_eq!(recommendation_id, finding_id);
    result_assert_eq!(recommendation_evidence, evidence_reference);
    result_assert_eq!(recommendation_period, 18);
    result_assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn duplicate_evidence_projects_once_per_subject_and_check() -> Result<(), Box<dyn Error>> {
    let first_resource = resource_key()?;
    let second_resource = ResourceKey {
        id: ResourceId::parse("second-versioned-archive")?,
        ..first_resource.clone()
    };
    let check = CheckId::StaleNoncurrentVersions;
    let evidence = stale_evidence();
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let first = assess_observation(PolicyObservationInput {
        check,
        evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: first_resource.id.as_str().as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([60; 32]),
        period: 60,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    let second = assess_observation(PolicyObservationInput {
        check,
        evidence,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: second_resource.id.as_str().as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([61; 32]),
        period: 60,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;

    let mut log = FindingLog::new();
    result_assert_eq!(log.record(first.finding())?, DedupOutcome::Added);
    result_assert!(matches!(
        log.record(first.finding())?,
        DedupOutcome::Duplicate { .. }
    ));
    result_assert_eq!(log.record(second.finding())?, DedupOutcome::Added);
    result_assert_eq!(log.entries().len(), 2);
    let findings: Vec<&Finding> = log.entries().iter().collect();
    let bindings: Vec<FindingResourceBinding<'_>> = findings
        .iter()
        .map(|finding| {
            let resource = if finding.subject_key() == first_resource.id.as_str().as_bytes() {
                &first_resource
            } else {
                &second_resource
            };
            FindingResourceBinding::new(finding, resource)
        })
        .collect();
    let source = policy_for(check).aws_source.as_bytes();
    let links = [(&first_resource, source), (&second_resource, source)];
    let coverage = [
        ResourceCoverageEvidence::new(&first_resource, Eligibility::Eligible, false, source),
        ResourceCoverageEvidence::new(&second_resource, Eligibility::Eligible, false, source),
    ];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: policy_for(check).id,
            status: SectionStatus::Unavailable,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&accounts, &resources, &contacts),
    )?;
    let policy_findings = [first, first, second];
    let projection = project_policy_findings(&view, &safe, &policy_findings)?;
    result_assert_eq!(projection.rows().len(), 2);
    result_assert!(
        projection
            .rows()
            .iter()
            .all(|row| row.policy_finding().assessment().id == policy_for(check).id)
    );
    result_assert!(
        projection
            .rows()
            .iter()
            .any(|row| row.policy_finding().finding().subject_key() == b"versioned-archive")
    );
    result_assert!(projection.rows().iter().any(|row| {
        row.policy_finding().finding().subject_key() == b"second-versioned-archive"
    }));
    result_assert!(
        projection
            .rows()
            .iter()
            .all(|row| row.row().period() == Some(60))
    );
    Ok(())
}

#[test]
fn same_subject_period_keeps_both_ws302_check_ids() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?;
    let stale = assess_observation(PolicyObservationInput {
        check: CheckId::StaleNoncurrentVersions,
        evidence: stale_evidence(),
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([62; 32]),
        period: 62,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    let markers = assess_observation(PolicyObservationInput {
        check: CheckId::ExpiredDeleteMarkers,
        evidence: marker_evidence(),
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_reference: EvidenceReference::from_bytes([63; 32]),
        period: 62,
        context,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    result_assert_eq!(stale.assessment().check, CheckId::StaleNoncurrentVersions);
    result_assert_eq!(markers.assessment().check, CheckId::ExpiredDeleteMarkers);
    result_assert_eq!(
        stale.finding().subject_key(),
        markers.finding().subject_key()
    );
    result_assert_eq!(stale.finding().period(), markers.finding().period());

    let mut log = FindingLog::new();
    result_assert_eq!(log.record(stale.finding())?, DedupOutcome::Added);
    result_assert_eq!(log.record(markers.finding())?, DedupOutcome::Added);
    result_assert!(matches!(
        log.record(stale.finding())?,
        DedupOutcome::Duplicate { .. }
    ));
    result_assert!(matches!(
        log.record(markers.finding())?,
        DedupOutcome::Duplicate { .. }
    ));
    result_assert_eq!(log.entries().len(), 2);
    let findings: Vec<&Finding> = log.entries().iter().collect();
    let bindings: Vec<FindingResourceBinding<'_>> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(finding, &resource))
        .collect();
    let stale_source = policy_for(CheckId::StaleNoncurrentVersions)
        .aws_source
        .as_bytes();
    let marker_source = policy_for(CheckId::ExpiredDeleteMarkers)
        .aws_source
        .as_bytes();
    let stale_links = [(&resource, stale_source)];
    let marker_links = [(&resource, marker_source)];
    let stale_coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        false,
        stale_source,
    )];
    let marker_coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        false,
        marker_source,
    )];
    let stale_findings: Vec<&Finding> = findings
        .iter()
        .copied()
        .filter(|finding| finding.rule_id() == stale.assessment().id.as_bytes())
        .collect();
    let marker_findings: Vec<&Finding> = findings
        .iter()
        .copied()
        .filter(|finding| finding.rule_id() == markers.assessment().id.as_bytes())
        .collect();
    result_assert_eq!(stale_findings.len(), 1);
    result_assert_eq!(marker_findings.len(), 1);

    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: stale.assessment().id,
            status: SectionStatus::Unavailable,
            findings: &stale_findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &stale_coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &stale_links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &bindings,
    )?;
    builder.add_section_with_finding_resources(
        SectionInput {
            id: markers.assessment().id,
            status: SectionStatus::Unavailable,
            findings: &marker_findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &marker_coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &marker_links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&accounts, &resources, &contacts),
    )?;
    let policy_findings = [stale, markers, stale, markers];
    let projection = project_policy_findings(&view, &safe, &policy_findings)?;
    result_assert_eq!(projection.rows().len(), 2);
    result_assert!(projection.rows().iter().any(|row| {
        row.policy_finding().assessment().id == "ws302.stale_noncurrent_versions"
            && row.policy_finding().assessment().evidence == stale_evidence()
            && row.row().period() == Some(62)
    }));
    result_assert!(projection.rows().iter().any(|row| {
        row.policy_finding().assessment().id == "ws302.expired_delete_markers"
            && row.policy_finding().assessment().evidence == marker_evidence()
            && row.row().period() == Some(62)
    }));
    Ok(())
}

#[test]
fn retained_consumer_state_rejects_adverse_replay_after_success() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let accepted_period: u64 = 50;
    let adverse_period = accepted_period
        .checked_add(1)
        .ok_or_else(|| std::io::Error::other("adverse period overflow"))?;
    let accepted = BucketEvidence {
        noncurrent_gib: Some(100),
        age_qualified_noncurrent_gib: Some(100),
        oldest_noncurrent_age_days: Some(95),
        ..stale_evidence()
    };
    let adverse = BucketEvidence {
        age_qualified_noncurrent_gib: None,
        ..accepted
    };
    let adverse_observed_at_ms = OBSERVED_AT_MS
        .checked_add(1)
        .ok_or_else(|| std::io::Error::other("adverse observation time overflow"))?;
    let prior_priced_envelope =
        Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross {
                usd_micros: 12_500_000,
            },
        })?;
    let prior_priced_finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: CheckId::StaleNoncurrentVersions.as_str().as_bytes(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_source: policy_for(CheckId::StaleNoncurrentVersions)
            .aws_source
            .as_bytes(),
        evidence_reference: period_reference(49)?,
        period: 49,
        envelope: prior_priced_envelope,
    })?;
    let accepted_result = assess_observation(PolicyObservationInput {
        check: CheckId::StaleNoncurrentVersions,
        evidence: accepted,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_reference: period_reference(50)?,
        period: 50,
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
    })?;
    let adverse_result = assess_observation(PolicyObservationInput {
        check: CheckId::StaleNoncurrentVersions,
        evidence: adverse,
        rates: S3Rates::unresolved(),
        rule_version: RULE_VERSION,
        subject_key: resource.id.as_str().as_bytes(),
        evidence_reference: period_reference(51)?,
        period: 51,
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        observed_at_ms: adverse_observed_at_ms,
        confidence_permille: 1000,
    })?;
    result_assert_eq!(
        adverse_result.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingAgeQualifiedNoncurrentGib
        ))
    );
    result_assert_eq!(
        adverse_result.finding().rule_id(),
        adverse_result.assessment().id.as_bytes()
    );
    result_assert_ne!(
        accepted_result.assessment().outcome,
        adverse_result.assessment().outcome
    );

    let mut log = FindingLog::new();
    result_assert_eq!(log.record(&prior_priced_finding)?, DedupOutcome::Added);
    result_assert_eq!(log.record(accepted_result.finding())?, DedupOutcome::Added);
    result_assert_eq!(log.record(adverse_result.finding())?, DedupOutcome::Added);
    result_assert_eq!(log.entries().len(), 3);
    let source = policy_for(CheckId::StaleNoncurrentVersions)
        .aws_source
        .as_bytes();
    let links = [(&resource, source)];
    let coverage = [ResourceCoverageEvidence::new(
        &resource,
        Eligibility::Eligible,
        false,
        source,
    )];
    let mut builder = ViewBuilder::new();
    let accepted_findings = [&prior_priced_finding, accepted_result.finding()];
    let accepted_bindings = accepted_findings
        .iter()
        .map(|finding| FindingResourceBinding::new(finding, &resource))
        .collect::<Vec<_>>();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "ws302.stale_noncurrent_versions",
            status: SectionStatus::Unavailable,
            findings: &accepted_findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        },
        &accepted_bindings,
    )?;
    let adverse_findings = [adverse_result.finding()];
    let adverse_binding = adverse_findings
        .first()
        .ok_or_else(|| std::io::Error::other("adverse finding binding missing"))?;
    let adverse_bindings = [FindingResourceBinding::new(adverse_binding, &resource)];
    builder.replace_section_with_finding_resources(
        SectionInput {
            id: "ws302.stale_noncurrent_versions",
            status: SectionStatus::Unavailable,
            findings: &adverse_findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 0,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Unknown,
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: adverse_observed_at_ms,
        },
        &adverse_bindings,
    )?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent(),
    )?;
    let adverse_policy_findings = [adverse_result];
    let adverse_projection = project_policy_findings(&view, &safe, &adverse_policy_findings)?;
    let current_sections = safe
        .safe_view()
        .get("sections")
        .and_then(serde_json::Value::as_array)
        .ok_or("current public report sections missing")?;
    let historical_sections = safe
        .safe_view()
        .get("historical_sections")
        .and_then(serde_json::Value::as_array)
        .ok_or("historical public report sections missing")?;
    let contains_period = |sections: &[serde_json::Value], period: u64| {
        sections.iter().any(|section| {
            section
                .get("findings")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|findings| {
                    findings.iter().any(|finding| {
                        finding.get("period").and_then(serde_json::Value::as_u64) == Some(period)
                            && finding
                                .get("resource")
                                .and_then(|item_resource| item_resource.get("id"))
                                .and_then(serde_json::Value::as_str)
                                == Some(resource.id.as_str())
                    })
                })
        })
    };
    result_assert!(!contains_period(current_sections, accepted_period));
    result_assert!(!contains_period(current_sections, 49));
    result_assert!(contains_period(historical_sections, accepted_period));
    result_assert!(contains_period(historical_sections, 49));
    result_assert!(contains_period(current_sections, adverse_period));
    let mut prior_priced_rows = safe
        .findings()
        .filter(|row| row.period() == Some(49) && row.resource_matches(&resource));
    let prior_priced_row = prior_priced_rows
        .next()
        .ok_or_else(|| std::io::Error::other("prior priced finding row missing"))?;
    ensure(
        prior_priced_rows.next().is_none(),
        "prior priced finding row must be unique",
    )?;
    result_assert_eq!(prior_priced_row.amount_basis(), Some("gross"));
    result_assert_eq!(prior_priced_row.amount_micros(), Some(12_500_000));
    let mut accepted_rows = safe
        .findings()
        .filter(|row| row.period() == Some(accepted_period) && row.resource_matches(&resource));
    let accepted_row = accepted_rows
        .next()
        .ok_or_else(|| std::io::Error::other("accepted finding row missing"))?;
    ensure(
        accepted_rows.next().is_none(),
        "accepted finding row must be unique",
    )?;
    result_assert!(
        accepted_row.rule_id().is_some_and(
            |rule_id| rule_id == &serde_json::json!(b"ws302.stale_noncurrent_versions")
        )
    );
    result_assert_eq!(accepted_row.amount_basis(), Some("uncertain"));
    result_assert_eq!(accepted_row.amount_micros(), Some(0));
    let mut current_rows = safe
        .findings()
        .filter(|row| row.period() == Some(adverse_period) && row.resource_matches(&resource));
    let current_row = current_rows
        .next()
        .ok_or_else(|| std::io::Error::other("current finding row missing"))?;
    ensure(
        current_rows.next().is_none(),
        "current finding row must be unique",
    )?;
    result_assert_eq!(current_row.amount_basis(), Some("absent"));
    result_assert_eq!(current_row.amount_micros(), None);
    result_assert!(
        current_row.rule_id().is_some_and(
            |rule_id| rule_id == &serde_json::json!(b"ws302.stale_noncurrent_versions")
        )
    );
    let adverse_finding_view = view
        .findings()
        .find(|finding| finding.finding() == adverse_result.finding())
        .ok_or_else(|| std::io::Error::other("adverse finding missing from current view"))?;
    let adverse_recommendation =
        SavingsRecommendationInput::new(adverse_finding_view, None, "USD", BillingPeriod::Monthly)?;
    let current_savings = encode_savings_csv(&view, &safe, &[adverse_recommendation])?;
    ensure(
        current_savings == format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n"),
        "adverse replacement emits no stale savings amount",
    )?;
    ensure(
        !current_savings.contains("12.50"),
        "previous priced amount is absent from current savings output",
    )?;
    let all_current_and_historical_findings: Vec<_> = safe.findings().collect();
    result_assert!(
        all_current_and_historical_findings.iter().any(|row| {
            row.period() == Some(accepted_period) && row.resource_matches(&resource)
        })
    );
    result_assert!(
        all_current_and_historical_findings
            .iter()
            .any(|row| { row.period() == Some(adverse_period) && row.resource_matches(&resource) })
    );
    result_assert_eq!(view.sections().len(), 1);
    result_assert_eq!(adverse_projection.rows().len(), 1);
    let adverse_projection_row = adverse_projection
        .rows()
        .first()
        .ok_or_else(|| std::io::Error::other("adverse report projection missing"))?;
    result_assert_eq!(
        adverse_projection_row
            .policy_finding()
            .assessment()
            .evidence,
        adverse
    );
    result_assert_eq!(
        adverse_projection_row.policy_finding().assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingAgeQualifiedNoncurrentGib
        ))
    );
    result_assert!(matches!(
        project_policy_findings(&view, &safe, &[accepted_result]),
        Err(PolicyFindingReportError::FindingNotInView)
    ));
    result_assert!(matches!(
        project_policy_findings(&view, &safe, &[accepted_result, adverse_result]),
        Err(PolicyFindingReportError::FindingNotInView)
    ));
    Ok(())
}

#[test]
fn positive_adverse_recovery_remains_check_and_evidence_bound() -> Result<(), Box<dyn Error>> {
    ensure(
        EvidenceContext::known(Eligibility::Eligible, b"").is_err(),
        "empty known scope is rejected",
    )?;
    let resource = resource_key()?;
    let cases = [
        (
            CheckId::StaleNoncurrentVersions,
            BucketEvidence {
                noncurrent_gib: Some(1),
                age_qualified_noncurrent_gib: Some(1),
                ..stale_at_age(Some(91), BucketProtection::Unprotected)
            },
            stale_at_age(None, BucketProtection::Unprotected),
            NotAssessedReason::MissingNoncurrentAge,
            "ws302.stale_noncurrent_versions",
        ),
        (
            CheckId::ExpiredDeleteMarkers,
            markers_at_count(Some(1), Some(true), BucketProtection::Unprotected),
            markers_at_count(None, Some(true), BucketProtection::Unprotected),
            NotAssessedReason::MissingMarkerCount,
            "ws302.expired_delete_markers",
        ),
    ];

    let accepted_reason = |check| match check {
        CheckId::StaleNoncurrentVersions => NotAssessedReason::MissingStaleRate,
        CheckId::ExpiredDeleteMarkers => NotAssessedReason::MissingMarkerRate,
    };
    for (index, (check, accepted, adverse, adverse_reason, stable_id)) in
        cases.into_iter().enumerate()
    {
        let converted_index = u64::try_from(index)?;
        let accepted_period =
            50u64
                .checked_add(converted_index.checked_mul(3).ok_or_else(|| {
                    std::io::Error::other("accepted period multiplication overflow")
                })?)
                .ok_or_else(|| std::io::Error::other("accepted period overflow"))?;
        let (success, ..) = publish_unpriced(check, accepted, &resource, accepted_period)?;
        result_assert_eq!(success.assessment().id, stable_id);
        result_assert_eq!(success.assessment().evidence, accepted);
        result_assert_eq!(
            success.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(accepted_reason(check)))
        );

        let adverse_period = accepted_period
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("adverse period overflow"))?;
        let (unknown, ..) = publish_unpriced(check, adverse, &resource, adverse_period)?;
        result_assert_eq!(unknown.assessment().id, stable_id);
        result_assert_eq!(unknown.assessment().evidence, adverse);
        result_assert_eq!(
            unknown.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(adverse_reason))
        );

        let missing_scope = assess_observation(PolicyObservationInput {
            check,
            evidence: accepted,
            rates: S3Rates::unresolved(),
            rule_version: RULE_VERSION,
            subject_key: resource.id.as_str().as_bytes(),
            evidence_reference: EvidenceReference::from_bytes([34; 32]),
            period: accepted_period
                .checked_add(2)
                .ok_or_else(|| std::io::Error::other("unknown-scope period overflow"))?,
            context: EvidenceContext::unknown_scope(Eligibility::Eligible),
            observed_at_ms: OBSERVED_AT_MS
                .checked_add(2)
                .ok_or_else(|| std::io::Error::other("unknown-scope observation time overflow"))?,
            confidence_permille: 1000,
        })?;
        result_assert_eq!(missing_scope.assessment().evidence, accepted);
        result_assert_eq!(
            missing_scope.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(accepted_reason(check)))
        );
        result_assert_eq!(
            missing_scope.finding().envelope().context().scope(),
            inventory_assessment::evidence::fact::ResourceScope::Unknown
        );
        let (scope_result, ..) = publish_unpriced_with_context(
            check,
            accepted,
            &resource,
            accepted_period.checked_add(2).ok_or_else(|| {
                std::io::Error::other("unknown-scope publication period overflow")
            })?,
            EvidenceContext::unknown_scope(Eligibility::Eligible),
        )?;
        result_assert_eq!(scope_result.assessment().id, stable_id);
        result_assert_eq!(scope_result.assessment().evidence, accepted);
        result_assert_eq!(
            scope_result.finding().envelope().context().scope(),
            inventory_assessment::evidence::fact::ResourceScope::Unknown
        );

        let recovery_period = accepted_period
            .checked_add(3)
            .ok_or_else(|| std::io::Error::other("recovery period overflow"))?;
        let (recovered, ..) = publish_unpriced(check, accepted, &resource, recovery_period)?;
        result_assert_eq!(recovered.assessment().id, stable_id);
        result_assert_eq!(recovered.assessment().evidence, accepted);
        result_assert_eq!(
            recovered.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(accepted_reason(check)))
        );
        result_assert_eq!(recovered.finding().period(), recovery_period);
        result_assert_eq!(
            recovered
                .finding()
                .selected_provenance()
                .evidence_reference(),
            period_reference(recovery_period)?
        );
        result_assert_eq!(recovered.finding().rule_id(), stable_id.as_bytes());
    }
    Ok(())
}

#[test]
fn incomplete_version_listing_cannot_create_a_consumer_finding() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    for (check, evidence) in [
        (
            CheckId::StaleNoncurrentVersions,
            BucketEvidence {
                version_listing_complete: Some(false),
                ..stale_at_age(Some(91), BucketProtection::Unprotected)
            },
        ),
        (
            CheckId::ExpiredDeleteMarkers,
            BucketEvidence {
                version_listing_complete: None,
                ..markers_at_count(Some(1), Some(true), BucketProtection::Unprotected)
            },
        ),
    ] {
        let finding = assess(check, evidence, S3Rates::unresolved());
        result_assert_eq!(
            finding.outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                NotAssessedReason::IncompleteVersionListing
            ))
        );
        let (published, ..) = publish_unpriced(check, evidence, &resource, 94)?;
        result_assert_eq!(
            published.assessment().outcome,
            AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                NotAssessedReason::IncompleteVersionListing
            ))
        );
    }
    Ok(())
}

#[test]
fn threshold_and_retention_controls_are_preserved_at_report_boundary() -> Result<(), Box<dyn Error>>
{
    let resource = resource_key()?;
    for age in [90, 91, 92] {
        let evidence = BucketEvidence {
            noncurrent_gib: Some(1),
            age_qualified_noncurrent_gib: Some(1),
            ..stale_at_age(Some(age), BucketProtection::Unprotected)
        };
        let report = publish_unpriced(
            CheckId::StaleNoncurrentVersions,
            evidence,
            &resource,
            60u64
                .checked_add(u64::try_from(age)?)
                .ok_or_else(|| std::io::Error::other("age threshold period overflow"))?,
        );
        if age == 90 {
            result_assert!(matches!(
                report,
                Err(error)
                    if error.downcast_ref::<PolicyFindingReportError>()
                        == Some(&PolicyFindingReportError::IneligibleFinding)
            ));
        } else {
            let (result, ..) = report?;
            result_assert_eq!(result.assessment().evidence, evidence);
            result_assert_eq!(
                result.assessment().outcome,
                AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                    NotAssessedReason::MissingStaleRate
                ))
            );
        }
    }

    let aggregate_only = markers_at_count(Some(1), Some(false), BucketProtection::Unprotected);
    let inner_aggregate_only = BucketEvidence {
        individually_qualified_expired_delete_marker_count: None,
        ..aggregate_only
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, inner_aggregate_only).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerCount
        ))
    );
    for count in [0, 1, 2] {
        let evidence = markers_at_count(Some(count), Some(true), BucketProtection::Unprotected);
        let period = 70u64
            .checked_add(u64::try_from(count)?)
            .ok_or_else(|| std::io::Error::other("threshold evidence period overflow"))?;
        let report = publish_unpriced(CheckId::ExpiredDeleteMarkers, evidence, &resource, period);
        if count == 0 {
            let report_error = report
                .err()
                .and_then(|error| error.downcast_ref::<PolicyFindingReportError>().copied());
            ensure_equal(
                report_error,
                Some(PolicyFindingReportError::IneligibleFinding),
                "threshold report rejection",
            )?;
        } else {
            let (result, ..) = report?;
            result_assert_eq!(result.assessment().evidence, evidence);
            result_assert_eq!(
                result.assessment().outcome,
                AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
                    NotAssessedReason::MissingMarkerRate
                ))
            );
        }
    }

    for protection in [
        BucketProtection::ObjectLockEnabled,
        BucketProtection::LegalHoldActive,
        BucketProtection::RestoreInProgress,
    ] {
        for (check, evidence, period) in [
            (
                CheckId::StaleNoncurrentVersions,
                stale_at_age(Some(95), protection),
                80,
            ),
            (
                CheckId::ExpiredDeleteMarkers,
                markers_at_count(Some(1), Some(true), protection),
                81,
            ),
        ] {
            let report = publish_unpriced(check, evidence, &resource, period);
            ensure(
                matches!(
                    report,
                    Err(error)
                        if error.downcast_ref::<PolicyFindingReportError>()
                            == Some(&PolicyFindingReportError::IneligibleFinding)
                ),
                "protected or restoring evidence cannot produce a cleanup finding",
            )?;
        }
    }
    Ok(())
}

#[test]
fn consumer_requires_current_markers_with_no_remaining_versions() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let mixed_qualifying_count = BucketEvidence {
        expired_delete_marker_count: Some(2500),
        individually_qualified_expired_delete_marker_count: Some(1),
        expired_marker_cleanup_action_enabled: Some(true),
        expired_markers_are_current: Some(true),
        no_remaining_object_versions: Some(true),
        ..marker_evidence()
    };
    let (qualified_subset, ..) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        mixed_qualifying_count,
        &resource,
        23,
    )?;
    result_assert_eq!(
        qualified_subset.assessment().evidence,
        mixed_qualifying_count
    );
    result_assert_eq!(
        qualified_subset.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    let noncurrent_marker = BucketEvidence {
        expired_markers_are_current: Some(false),
        ..mixed_qualifying_count
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, noncurrent_marker).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    let remaining_versions = BucketEvidence {
        no_remaining_object_versions: Some(false),
        ..mixed_qualifying_count
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, remaining_versions).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    let insufficient_subset = BucketEvidence {
        individually_qualified_expired_delete_marker_count: Some(0),
        ..mixed_qualifying_count
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, insufficient_subset).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    for (evidence, period, expected) in [
        (
            noncurrent_marker,
            24,
            AssessmentOutcome::Unpriced(UnpricedReason::NotEligible),
        ),
        (
            remaining_versions,
            25,
            AssessmentOutcome::Unpriced(UnpricedReason::NotEligible),
        ),
        (
            insufficient_subset,
            26,
            AssessmentOutcome::Unpriced(UnpricedReason::NotEligible),
        ),
    ] {
        let result = assess_observation(PolicyObservationInput {
            check: CheckId::ExpiredDeleteMarkers,
            evidence,
            rates: S3Rates::unresolved(),
            context: EvidenceContext::known(
                Eligibility::Eligible,
                resource.id.as_str().as_bytes(),
            )?,
            subject_key: resource.id.as_str().as_bytes(),
            evidence_reference: period_reference(period)?,
            period,
            observed_at_ms: OBSERVED_AT_MS,
            confidence_permille: 1000,
            rule_version: RULE_VERSION,
        })?;
        result_assert_eq!(result.assessment().outcome, expected);
    }

    let missing_current = BucketEvidence {
        expired_markers_are_current: None,
        no_remaining_object_versions: Some(true),
        ..marker_evidence()
    };
    let (missing_current_result, ..) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        missing_current,
        &resource,
        24,
    )?;
    result_assert_eq!(
        missing_current_result.assessment().evidence,
        missing_current
    );
    result_assert_eq!(
        missing_current_result.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerCurrentStatus
        ))
    );
    let missing_remaining = BucketEvidence {
        expired_markers_are_current: Some(true),
        no_remaining_object_versions: None,
        ..marker_evidence()
    };
    let (missing_remaining_result, ..) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        missing_remaining,
        &resource,
        25,
    )?;
    result_assert_eq!(
        missing_remaining_result.assessment().evidence,
        missing_remaining
    );
    result_assert_eq!(
        missing_remaining_result.assessment().outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingRemainingObjectVersions
        ))
    );
    Ok(())
}

#[test]
fn missing_marker_lifecycle_and_active_counterexample_remain_unpriced() -> Result<(), Box<dyn Error>>
{
    let unknown_lifecycle = BucketEvidence {
        expired_marker_lifecycle_enabled: None,
        ..marker_evidence()
    };
    result_assert_eq!(
        assessment(CheckId::ExpiredDeleteMarkers, unknown_lifecycle).outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );
    let (_, _, _, _, _, _, _, _, projected_missing_lifecycle) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        unknown_lifecycle,
        &resource_key()?,
        19,
    )?;
    result_assert_eq!(
        projected_missing_lifecycle,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerLifecycle
        ))
    );
    let (_, _, _, _, _, _, _, _, projected_missing_rate) = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        marker_evidence(),
        &resource_key()?,
        20,
    )?;
    result_assert_eq!(
        projected_missing_rate,
        AssessmentOutcome::Unpriced(UnpricedReason::NotAssessed(
            NotAssessedReason::MissingMarkerRate
        ))
    );
    let disabled = BucketEvidence {
        versioning: VersioningState::Suspended,
        ..stale_evidence()
    };
    let result = assessment(CheckId::StaleNoncurrentVersions, disabled);
    let disabled_report = publish_unpriced(
        CheckId::StaleNoncurrentVersions,
        disabled,
        &resource_key()?,
        22,
    );
    ensure(
        matches!(
            disabled_report,
            Err(error)
                if error.downcast_ref::<PolicyFindingReportError>()
                    == Some(&PolicyFindingReportError::IneligibleFinding)
        ),
        "disabled versioning must be rejected at report projection",
    )?;
    result_assert_eq!(
        result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    result_assert_eq!(result.remediation, None);

    let unversioned = BucketEvidence {
        versioning: VersioningState::Unversioned,
        ..marker_evidence()
    };
    let marker_result = assessment(CheckId::ExpiredDeleteMarkers, unversioned);
    let unversioned_report = publish_unpriced(
        CheckId::ExpiredDeleteMarkers,
        unversioned,
        &resource_key()?,
        23,
    );
    ensure(
        matches!(
            unversioned_report,
            Err(error)
                if error.downcast_ref::<PolicyFindingReportError>()
                    == Some(&PolicyFindingReportError::IneligibleFinding)
        ),
        "unversioned bucket must be rejected at report projection",
    )?;
    result_assert_eq!(
        marker_result.outcome,
        AssessmentOutcome::Unpriced(UnpricedReason::NotEligible)
    );
    result_assert_eq!(marker_result.remediation, None);
    Ok(())
}
