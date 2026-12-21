//! aiws303 — consumer gate for the ws303 S3 hygiene checks through the
//! existing savings projection boundary.
//!
//! Exercises the production path only: a ws303-evidenced S3 finding flows
//! through WS303's `project_recommendation`, the unchanged
//! `SavingsRecommendationInput::new`/`encode_savings_csv` contract and the
//! share-safe report. Valid → rejected → recovered is asserted on the actual
//! computed CSV, never on echoes. Unknown evidence is never priced, zeroed or
//! recast; the coverage column carries the unknown marker and the amount
//! column stays empty.
//!
//! Unit convention: ws303 rates are USD micros per GiB-month and priced
//! `monthly_savings` is USD micros per month. The finding's `usd_micros`
//! carries that same monthly total without rescaling. Public CSV amount
//! strings are decimal USD, where 1 USD = 1_000_000 USD micros.

use std::error::Error;

use proptest::prelude::*;
use proptest::test_runner::{RngSeed, TestCaseError};

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, Finding, FindingLog, ObservationInput, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsInputError, SavingsRecommendationInput,
    UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv, rows,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::ws303::projection::{
    Assessment, ProjectionError, assess, project_recommendation,
};
use inventory_assessment::waste::ws303::{
    BucketEvidence, COLD_DAYS_THRESHOLD, CheckId, Classification, NotAssessedReason, Rates,
    SAVINGS_THRESHOLD, VERSION_COUNT_THRESHOLD, Versioning,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(format!(
                "assertion failed: {} == {} (left: {left:?}, right: {right:?})",
                stringify!($left),
                stringify!($right),
            )
            .into());
        }
    }};
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    }};
}


const BUCKET_ACCOUNT: &str = "123456789012";

fn bucket_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(BUCKET_ACCOUNT)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn ws303_observation(
    check: CheckId,
    subject: &[u8],
    source: &[u8],
    assessment: Assessment,
    observed_at_ms: u64,
) -> Result<ObservationInput<'_>, Box<dyn Error>> {
    let amount_basis = assessment.amount_basis();
    let (coverage_class, reason_code) = match assessment.classification() {
        Classification::NotAssessed(NotAssessedReason::MissingRate) => {
            (CoverageClass::Partial, ReasonCode::PartialCoverage)
        }
        Classification::NotAssessed(_) => (CoverageClass::NoCoverage, ReasonCode::FieldAbsent),
        _ if amount_basis == AmountBasis::Absent => {
            (CoverageClass::NoCoverage, ReasonCode::FieldAbsent)
        }
        _ => (CoverageClass::Fresh, ReasonCode::None),
    };
    Ok(ObservationInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: b"2",
        subject_key: subject,
        evidence_source: source,
        evidence_reference: EvidenceReference::from_bytes([19; 32]),
        period: 19,
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class,
        reason_code,
        observed_at_ms,
        confidence_permille: 1000,
        amount_basis,
    })
}

fn ws303_finding(
    check: CheckId,
    subject: &[u8],
    source: &[u8],
    assessment: Assessment,
) -> Result<Finding, Box<dyn Error>> {
    let mut log = FindingLog::new();
    let observation = ws303_observation(check, subject, source, assessment, 1_735_689_600_000)?;
    ensure_eq!(log.record_observation(observation)?, DedupOutcome::Added);
    ensure!(matches!(
        log.record_observation(observation)?,
        DedupOutcome::Duplicate { .. }
    ));
    Ok(first_log_finding(&log)?.to_owned())
}

fn first_log_finding(log: &FindingLog) -> Result<&Finding, Box<dyn Error>> {
    log.entries()
        .first()
        .ok_or_else(|| "expected WS303 finding in log".into())
}

fn production_assessment(
    check: CheckId,
    evidence: BucketEvidence,
    rates: Rates,
    subject: &[u8],
) -> Result<Assessment, Box<dyn Error>> {
    assess(
        check,
        evidence,
        rates,
        subject,
        19,
        VERSION_COUNT_THRESHOLD,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    )
    .map_err(|error| error.into())
}

fn versioned_bucket(count: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Enabled,
        noncurrent_version_count: Some(count),
        noncurrent_version_bytes_gib: Some(bytes),
        standard_object_bytes_gib: None,
        days_since_last_access: None,
        lookback_coverage_days: None,
        has_noncurrent_expiration_rule: Some(false),
        has_cold_transition_rule: None,
        retention_protection: Some(false),
    }
}

fn cold_bucket(days: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Disabled,
        noncurrent_version_count: None,
        noncurrent_version_bytes_gib: None,
        standard_object_bytes_gib: Some(bytes),
        days_since_last_access: Some(days),
        lookback_coverage_days: Some(COLD_DAYS_THRESHOLD),
        has_noncurrent_expiration_rule: None,
        has_cold_transition_rule: Some(false),
        retention_protection: Some(false),
    }
}

/// No production S3 resolver currently provides region/currency/effective-date
/// bound prices, so public policy calls remain explicitly unpriced.
fn resolved_rates() -> Rates {
    Rates::unresolved()
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    view_for_findings(&[finding], key, source, status)
}

fn view_for_findings<'a>(
    findings: &[&'a Finding],
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "savings",
        status,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, source)],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    if cost_consent {
        policy = policy.with_cost_consent();
    }
    Ok(share_view(view, &policy)?)
}

/// `amount` is decimal USD, unlike the classifier's integer USD-micro total.
fn recommendation<'a>(
    view: &AssessmentView<'a>,
    assessment: Assessment,
    amount: Option<&'a str>,
    currency: &'a str,
    period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, ProjectionError> {
    let finding = view
        .findings()
        .next()
        .ok_or(ProjectionError::Input(SavingsInputError::InvalidAmount))?;
    project_recommendation(finding, assessment, amount, currency, period)
}

#[test]
fn version_accumulation_without_authoritative_s3_prices_stays_unpriced()
-> Result<(), Box<dyn Error>> {
    let subject = b"ws303-accumulating-bucket";
    let key = bucket_key("ws303-accumulating-bucket")?;
    let source = b"cur://ws303-versions";
    let versioned = versioned_bucket(VERSION_COUNT_THRESHOLD, 1_250_000);
    let assessment = production_assessment(
        CheckId::S3VersionAccumulation,
        versioned,
        resolved_rates(),
        subject,
    )?;
    ensure_eq!(
        assessment.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(assessment.amount_basis(), AmountBasis::Absent);
    let rejected = production_assessment(
        CheckId::S3VersionAccumulation,
        BucketEvidence {
            noncurrent_version_count: None,
            ..versioned
        },
        resolved_rates(),
        subject,
    )?;
    ensure_eq!(
        rejected.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let mut log = FindingLog::new();
    let valid_observation = ObservationInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        ..ws303_observation(
            CheckId::S3VersionAccumulation,
            subject,
            source,
            assessment,
            1_735_689_600_000,
        )?
    };
    ensure_eq!(valid_observation.coverage_class, CoverageClass::Partial);
    ensure_eq!(valid_observation.reason_code, ReasonCode::PartialCoverage);
    ensure_eq!(
        log.record_observation(valid_observation)?,
        DedupOutcome::Added
    );
    let rejected_observation = ws303_observation(
        CheckId::S3VersionAccumulation,
        subject,
        source,
        rejected,
        1_735_689_601_000,
    )?;
    ensure_eq!(
        rejected_observation.coverage_class,
        CoverageClass::NoCoverage
    );
    ensure_eq!(rejected_observation.reason_code, ReasonCode::FieldAbsent);
    ensure!(matches!(
        log.record_observation(rejected_observation)?,
        DedupOutcome::Replaced { .. }
    ));
    ensure_eq!(log.len(), 1);
    ensure_eq!(first_log_finding(&log)?.amount_basis(), AmountBasis::Absent);
    ensure_eq!(
        first_log_finding(&log)?.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().observed_at_ms(),
        1_735_689_601_000
    );
    let recovered_observation = ws303_observation(
        CheckId::S3VersionAccumulation,
        subject,
        source,
        assessment,
        1_735_689_602_000,
    )?;
    ensure_eq!(recovered_observation.coverage_class, CoverageClass::Partial);
    ensure_eq!(
        recovered_observation.reason_code,
        ReasonCode::PartialCoverage
    );
    ensure!(matches!(
        log.record_observation(recovered_observation)?,
        DedupOutcome::Replaced { .. }
    ));
    ensure_eq!(log.len(), 1);
    ensure_eq!(first_log_finding(&log)?.amount_basis(), AmountBasis::Absent);
    ensure_eq!(
        first_log_finding(&log)?.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().observed_at_ms(),
        1_735_689_601_000
    );
    let finding = first_log_finding(&log)?;
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let safe = safe_report(&view, true)?;
    let row = recommendation(
        &view,
        assessment,
        Some("12.50"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(row.amount().is_none());
    let csv = encode_savings_csv(&view, &safe, &[row])?;
    ensure_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    // A rejected period cannot reuse the successful unpriced result.
    ensure_eq!(
        recommendation(
            &view,
            assessment,
            Some("12.50"),
            "USD",
            BillingPeriod::Hourly
        ),
        Err(ProjectionError::UnsupportedBillingPeriod)
    );
    let recovered = recommendation(
        &view,
        assessment,
        Some("12.50"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(recovered.amount().is_none());
    ensure_eq!(encode_savings_csv(&view, &safe, &[recovered])?, csv);
    Ok(())
}

#[test]
fn projection_rejects_a_non_s3_resource_even_when_subject_id_matches() -> Result<(), Box<dyn Error>>
{
    let subject = b"ws303-resource-kind-mismatch";
    let mut ec2_key = bucket_key("ws303-resource-kind-mismatch")?;
    ec2_key.kind = Kind::parse("AWS::EC2::Instance")?;
    let source = b"cur://ws303-kind-mismatch";
    let assessment = production_assessment(
        CheckId::S3VersionAccumulation,
        versioned_bucket(VERSION_COUNT_THRESHOLD, 100),
        resolved_rates(),
        subject,
    )?;
    let finding = ws303_finding(CheckId::S3VersionAccumulation, subject, source, assessment)?;
    let view = view_for(&finding, &ec2_key, source, SectionStatus::Partial)?;
    let finding_view = view
        .findings()
        .next()
        .ok_or("missing WS303 finding")?;
    ensure_eq!(finding_view.resource(), &ec2_key);
    ensure_eq!(
        finding_view.resource().id.as_str(),
        "ws303-resource-kind-mismatch"
    );
    ensure_eq!(
        project_recommendation(
            finding_view,
            assessment,
            Some("1.00"),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ProjectionError::FindingMismatch)
    );
    Ok(())
}

#[test]
fn unknown_amount_and_withheld_consent_stay_unknown_never_zero() -> Result<(), Box<dyn Error>> {
    let subject = b"ws303-cold-standard-bucket";
    let key = bucket_key("ws303-cold-standard-bucket")?;
    let source = b"cur://ws303-cold";
    let unknown_evidence = BucketEvidence {
        days_since_last_access: None,
        lookback_coverage_days: None,
        versioning: Versioning::Disabled,
        noncurrent_version_count: None,
        noncurrent_version_bytes_gib: None,
        standard_object_bytes_gib: Some(1_000),
        has_noncurrent_expiration_rule: None,
        has_cold_transition_rule: Some(false),
        retention_protection: Some(false),
    };
    let unknown_classification = production_assessment(
        CheckId::S3ColdStandardObjects,
        unknown_evidence,
        resolved_rates(),
        subject,
    )?;
    let finding = ws303_finding(
        CheckId::S3ColdStandardObjects,
        subject,
        source,
        unknown_classification,
    )?;
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let unknown = recommendation(
        &view,
        unknown_classification,
        None,
        "USD",
        BillingPeriod::Monthly,
    )?;
    let consented = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &consented, &[unknown])?;
    ensure_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    ensure!(!csv.contains(",0,"));
    // Consent cannot turn an unpriced finding into a known-price row.
    let supplied = recommendation(
        &view,
        unknown_classification,
        Some("9.00"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(supplied.amount().is_none());
    ensure_eq!(
        encode_savings_csv(&view, &consented, &[supplied])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    // Withheld consent hides the supplied amount too.
    let withheld = safe_report(&view, false)?;
    ensure_eq!(
        encode_savings_csv(&view, &withheld, &[supplied])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn cold_standard_stable_id_projects_through_the_same_consumer() -> Result<(), Box<dyn Error>> {
    let subject = b"ws303-cold-standard-bucket";
    let key = bucket_key("ws303-cold-standard-bucket")?;
    let source = b"cur://ws303-cold-id";
    let evidence = cold_bucket(COLD_DAYS_THRESHOLD, 1_000);
    let assessment = production_assessment(
        CheckId::S3ColdStandardObjects,
        evidence,
        resolved_rates(),
        subject,
    )?;
    ensure_eq!(
        assessment.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(assessment.amount_basis(), AmountBasis::Absent);
    let finding = ws303_finding(CheckId::S3ColdStandardObjects, subject, source, assessment)?;
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let safe = safe_report(&view, true)?;
    let row = recommendation(
        &view,
        assessment,
        Some("0.010000"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(row.amount().is_none());
    ensure_eq!(
        encode_savings_csv(&view, &safe, &[row])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn cold_standard_missing_lookback_scope_and_rate_stay_unpriced_after_valid_observation()
-> Result<(), Box<dyn Error>> {
    let subject = b"ws303-cold-recovery-bucket";
    let key = bucket_key("ws303-cold-recovery-bucket")?;
    let source = b"cur://ws303-cold-recovery";
    let evidence = cold_bucket(COLD_DAYS_THRESHOLD, 1_000);
    let assessment = production_assessment(
        CheckId::S3ColdStandardObjects,
        evidence,
        resolved_rates(),
        subject,
    )?;
    ensure_eq!(
        assessment.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let finding = ws303_finding(CheckId::S3ColdStandardObjects, subject, source, assessment)?;
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let safe = safe_report(&view, true)?;
    let row = recommendation(
        &view,
        assessment,
        Some("0.010000"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(row.amount().is_none());
    let valid_csv = encode_savings_csv(&view, &safe, &[row])?;
    ensure!(valid_csv.contains("monthly,unknown"));

    let incomplete_lookback = BucketEvidence {
        lookback_coverage_days: Some(30),
        ..evidence
    };
    let rejected = production_assessment(
        CheckId::S3ColdStandardObjects,
        incomplete_lookback,
        resolved_rates(),
        subject,
    )?;
    ensure_eq!(
        rejected.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    ensure_eq!(rejected.amount_basis(), AmountBasis::Absent);
    let recovered = production_assessment(
        CheckId::S3ColdStandardObjects,
        evidence,
        resolved_rates(),
        subject,
    )?;
    ensure_eq!(
        recovered.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let mut log = FindingLog::new();
    let valid_observation = ObservationInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        ..ws303_observation(
            CheckId::S3ColdStandardObjects,
            subject,
            source,
            assessment,
            1_735_689_600_000,
        )?
    };
    ensure_eq!(valid_observation.coverage_class, CoverageClass::Partial);
    ensure_eq!(valid_observation.reason_code, ReasonCode::PartialCoverage);
    ensure_eq!(
        log.record_observation(valid_observation)?,
        DedupOutcome::Added
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().coverage_class(),
        CoverageClass::Partial
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().reason_code(),
        ReasonCode::PartialCoverage
    );
    let rejected_observation = ObservationInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        ..ws303_observation(
            CheckId::S3ColdStandardObjects,
            subject,
            source,
            rejected,
            1_735_689_601_000,
        )?
    };
    ensure_eq!(
        rejected_observation.coverage_class,
        CoverageClass::NoCoverage
    );
    ensure_eq!(rejected_observation.reason_code, ReasonCode::FieldAbsent);
    ensure!(matches!(
        log.record_observation(rejected_observation)?,
        DedupOutcome::Replaced { .. }
    ));
    ensure_eq!(log.len(), 1);
    ensure_eq!(first_log_finding(&log)?.amount_basis(), AmountBasis::Absent);
    ensure_eq!(
        first_log_finding(&log)?.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().observed_at_ms(),
        1_735_689_601_000
    );
    let recovered_observation = ObservationInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        ..ws303_observation(
            CheckId::S3ColdStandardObjects,
            subject,
            source,
            recovered,
            1_735_689_602_000,
        )?
    };
    ensure_eq!(recovered_observation.coverage_class, CoverageClass::Partial);
    ensure_eq!(
        recovered_observation.reason_code,
        ReasonCode::PartialCoverage
    );
    ensure!(matches!(
        log.record_observation(recovered_observation)?,
        DedupOutcome::Replaced { .. }
    ));
    ensure_eq!(log.len(), 1);
    ensure_eq!(first_log_finding(&log)?.amount_basis(), AmountBasis::Absent);
    ensure_eq!(
        first_log_finding(&log)?.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    ensure_eq!(
        first_log_finding(&log)?.envelope().observed_at_ms(),
        1_735_689_601_000
    );
    let finding = first_log_finding(&log)?;
    ensure_eq!(
        finding.envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    ensure_eq!(finding.envelope().reason_code(), ReasonCode::FieldAbsent);
    ensure_eq!(finding.envelope().observed_at_ms(), 1_735_689_601_000);
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let safe = safe_report(&view, true)?;
    let row = recommendation(
        &view,
        rejected,
        Some("88.00"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(row.amount().is_none());
    ensure_eq!(encode_savings_csv(&view, &safe, &[row])?, valid_csv);

    let row = recommendation(
        &view,
        recovered,
        Some("88.00"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    ensure!(row.amount().is_none());
    ensure_eq!(encode_savings_csv(&view, &safe, &[row])?, valid_csv);
    Ok(())
}

#[test]
fn missing_or_short_cold_lookback_projects_unknown_through_consumer() -> Result<(), Box<dyn Error>>
{
    let subject = b"ws303-incomplete-lookback";
    let key = bucket_key("ws303-incomplete-lookback")?;
    let source = b"cur://ws303-incomplete-lookback";
    for evidence in [
        BucketEvidence {
            lookback_coverage_days: None,
            ..cold_bucket(COLD_DAYS_THRESHOLD, 400)
        },
        BucketEvidence {
            lookback_coverage_days: Some(30),
            ..cold_bucket(COLD_DAYS_THRESHOLD, 400)
        },
    ] {
        let assessment = production_assessment(
            CheckId::S3ColdStandardObjects,
            evidence,
            resolved_rates(),
            subject,
        )?;
        ensure_eq!(
            assessment.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingSignal)
        );
        ensure_eq!(assessment.amount_basis(), AmountBasis::Absent);
        let finding = ws303_finding(CheckId::S3ColdStandardObjects, subject, source, assessment)?;
        let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
        let safe = safe_report(&view, true)?;
        let row = recommendation(
            &view,
            assessment,
            Some("500.00"),
            "USD",
            BillingPeriod::Monthly,
        )?;
        ensure!(row.amount().is_none());
        ensure_eq!(
            encode_savings_csv(&view, &safe, &[row])?,
            format!(
                "{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
            )
        );
    }
    Ok(())
}

#[test]
fn both_stable_policy_ids_keep_unpriced_observations_unknown_at_consumer()
-> Result<(), Box<dyn Error>> {
    for (check, subject, evidence) in [
        (
            CheckId::S3VersionAccumulation,
            "ws303-consumer-version",
            versioned_bucket(VERSION_COUNT_THRESHOLD, 500),
        ),
        (
            CheckId::S3ColdStandardObjects,
            "ws303-consumer-cold",
            cold_bucket(COLD_DAYS_THRESHOLD, 400),
        ),
    ] {
        let key = bucket_key(subject)?;
        let source = format!("cur://{subject}");
        let assessment =
            production_assessment(check, evidence, resolved_rates(), subject.as_bytes())?;
        ensure_eq!(
            assessment.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        ensure_eq!(assessment.amount_basis(), AmountBasis::Absent);
        let finding = ws303_finding(check, subject.as_bytes(), source.as_bytes(), assessment)?;
        ensure_eq!(finding.rule_id(), check.as_str().as_bytes());
        let view = view_for(&finding, &key, source.as_bytes(), SectionStatus::Partial)?;
        let safe = safe_report(&view, true)?;
        let recommendation = recommendation(
            &view,
            assessment,
            Some("999.00"),
            "USD",
            BillingPeriod::Monthly,
        )?;
        ensure!(recommendation.amount().is_none());
        let mut projected = rows(&view, &safe, &[recommendation])?;
        let row = projected.next().ok_or("missing unpriced WS303 row")?;
        ensure_eq!(row.finding_id(), finding.stable_id());
        ensure_eq!(
            row.evidence_reference(),
            finding.selected_provenance().evidence_reference()
        );
        ensure!(projected.next().is_none());
        ensure_eq!(
            encode_savings_csv(&view, &safe, &[recommendation])?,
            format!(
                "{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
            )
        );
    }
    Ok(())
}

#[test]
fn absent_evidence_is_unknown_not_assessed_not_zeroed() -> Result<(), Box<dyn Error>> {
    let subject = b"ws303-no-evidence-bucket";
    let key = bucket_key("ws303-no-evidence-bucket")?;
    let source = b"cur://ws303-absent";
    let no_evidence = BucketEvidence {
        noncurrent_version_count: None,
        ..versioned_bucket(0, 0)
    };
    let absent = production_assessment(
        CheckId::S3VersionAccumulation,
        no_evidence,
        resolved_rates(),
        subject,
    )?;
    let finding = ws303_finding(CheckId::S3VersionAccumulation, subject, source, absent)?;
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let recommendation = recommendation(&view, absent, None, "USD", BillingPeriod::Monthly)?;
    let safe = safe_report(&view, true)?;
    ensure_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn threshold_reached_with_unresolved_rates_projects_missing_rate_metadata()
-> Result<(), Box<dyn Error>> {
    for (check, subject, evidence) in [
        (
            CheckId::S3VersionAccumulation,
            "ws303-threshold-version-missing-rate",
            versioned_bucket(VERSION_COUNT_THRESHOLD, 25),
        ),
        (
            CheckId::S3ColdStandardObjects,
            "ws303-threshold-cold-missing-rate",
            cold_bucket(COLD_DAYS_THRESHOLD, 25),
        ),
    ] {
        let source = format!("cur://{subject}");
        let assessment =
            production_assessment(check, evidence, resolved_rates(), subject.as_bytes())?;
        ensure_eq!(
            assessment.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        ensure_eq!(assessment.amount_basis(), AmountBasis::Absent);
        let finding = ws303_finding(check, subject.as_bytes(), source.as_bytes(), assessment)?;
        ensure_eq!(finding.rule_id(), check.as_str().as_bytes());
        ensure_eq!(finding.envelope().coverage_class(), CoverageClass::Partial);
        ensure_eq!(
            finding.envelope().reason_code(),
            ReasonCode::PartialCoverage
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 32,
        rng_seed: RngSeed::Fixed(0x303_2026),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn policy_thresholds_and_decimal_amounts_remain_unknown_at_consumer(
        version_count in 9_998i128..10_003,
        cold_days in 88i128..93,
        bytes_gib in 0i128..=1_000,
        whole_dollars in 0u32..1_000,
        fraction in 0u16..10_000,
    ) -> Result<(), TestCaseError> {
        let amount = format!("{whole_dollars}.{fraction:04}");
        let policies = [
            (
                CheckId::S3VersionAccumulation,
                versioned_bucket(version_count, bytes_gib),
                version_count,
                version_count >= VERSION_COUNT_THRESHOLD,
                version_count == VERSION_COUNT_THRESHOLD,
                "ws303-property-version",
            ),
            (
                CheckId::S3ColdStandardObjects,
                cold_bucket(cold_days, bytes_gib),
                cold_days,
                cold_days >= COLD_DAYS_THRESHOLD,
                cold_days == COLD_DAYS_THRESHOLD,
                "ws303-property-cold",
            ),
        ];
        for (check, evidence, signal, signal_reached, exactly_at_threshold, subject) in policies {
            let source = format!("cur://{subject}");
            let assessment = assess(
                check,
                evidence,
                resolved_rates(),
                subject.as_bytes(),
                19,
                VERSION_COUNT_THRESHOLD,
                COLD_DAYS_THRESHOLD,
                SAVINGS_THRESHOLD,
            ).map_err(|error| TestCaseError::fail(error.to_string()))?;
            if exactly_at_threshold {
                prop_assert_eq!(
                    assessment.classification(),
                    Classification::NotAssessed(NotAssessedReason::MissingRate)
                );
            } else if signal_reached {
                prop_assert!(matches!(assessment.classification(), Classification::NotAssessed(_)));
            } else {
                prop_assert_eq!(
                    assessment.classification(),
                    Classification::BelowThreshold { signal }
                );
            }
            prop_assert_eq!(assessment.amount_basis(), AmountBasis::Absent);
            let finding = ws303_finding(check, subject.as_bytes(), source.as_bytes(), assessment)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(finding.rule_id(), check.as_str().as_bytes());
            if signal_reached {
                prop_assert_eq!(finding.envelope().coverage_class(), CoverageClass::Partial);
                prop_assert_eq!(finding.envelope().reason_code(), ReasonCode::PartialCoverage);
            }
            let key = bucket_key(subject)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let view = view_for(&finding, &key, source.as_bytes(), SectionStatus::Partial)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let safe = safe_report(&view, true)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let row = recommendation(
                &view,
                assessment,
                Some(&amount),
                "USD",
                BillingPeriod::Monthly,
            ).map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert!(row.amount().is_none());
            prop_assert_eq!(
                encode_savings_csv(&view, &safe, &[row])
                    .map_err(|error| TestCaseError::fail(error.to_string()))?,
                format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
            );
        }
        Ok(())
    }
}


