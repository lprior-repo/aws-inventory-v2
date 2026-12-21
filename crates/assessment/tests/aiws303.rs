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

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, Finding, FindingLog, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv, rows,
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

const BUCKET_ACCOUNT: &str = "123456789012";

/// Extract the classifier's monthly USD micros without changing scale.
fn priced_micros(assessment: Assessment) -> Result<Option<u64>, Box<dyn Error>> {
    match assessment.classification() {
        Classification::Priced { monthly_savings } => Ok(Some(u64::try_from(monthly_savings)?)),
        Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible => Ok(None),
    }
}

/// Format monthly USD micros as a decimal-USD string for the public CSV input.
fn priced_amount(assessment: Assessment) -> Result<String, Box<dyn Error>> {
    let micros = priced_micros(assessment)?.ok_or("priced classification required")?;
    Ok(format!("{}.{:06}", micros / 1_000_000, micros % 1_000_000))
}

fn bucket_key(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(BUCKET_ACCOUNT)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(id)?,
    })
}

fn ws303_finding(
    check: CheckId,
    subject: &[u8],
    source: &[u8],
    assessment: Assessment,
) -> Result<Finding, Box<dyn Error>> {
    // AmountBasis::usd_micros and monthly_savings have identical units.
    let amount_basis = assessment.amount_basis();
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add(BUCKET_ACCOUNT.len()))?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(BUCKET_ACCOUNT.as_bytes());
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, &scope)?,
        if amount_basis == AmountBasis::Absent {
            CoverageClass::NoCoverage
        } else {
            CoverageClass::Fresh
        },
        if amount_basis == AmountBasis::Absent {
            ReasonCode::FieldAbsent
        } else {
            ReasonCode::None
        },
        1_735_689_600_000,
        1000,
        amount_basis,
    )?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"2",
        subject,
        source,
        EvidenceReference::from_bytes([19; 32]),
        19,
        envelope,
    )?)
}

fn production_assessment(
    check: CheckId,
    evidence: BucketEvidence,
    rates: Rates,
    subject: &[u8],
) -> Assessment {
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
    .expect("WS303 fixture savings fit AmountBasis")
}

fn versioned_bucket(count: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Enabled,
        noncurrent_version_count: Some(count),
        noncurrent_version_bytes_gib: Some(bytes),
        standard_object_bytes_gib: None,
        days_since_last_access: None,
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
        has_noncurrent_expiration_rule: None,
        has_cold_transition_rule: Some(false),
        retention_protection: Some(false),
    }
}

/// Fixture rates are USD micros per GiB-month, not whole-USD rates.
fn resolved_rates() -> Rates {
    Rates {
        noncurrent_per_gib_month: Some(10),
        standard_per_gib_month: Some(23),
        cold_per_gib_month: Some(13),
    }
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
fn valid_priced_then_rejected_then_recovered_projects_the_same_row() -> Result<(), Box<dyn Error>> {
    let subject = b"ws303-accumulating-bucket";
    let key = bucket_key("ws303-accumulating-bucket")?;
    let source = b"cur://ws303-versions";
    let priced = production_assessment(
        CheckId::S3VersionAccumulation,
        versioned_bucket(20_000, 1_250_000),
        resolved_rates(),
        subject,
    );
    // 12_500_000 USD micros/month formats as 12.500000 USD/month.
    assert_eq!(
        priced.classification(),
        Classification::Priced {
            monthly_savings: 12_500_000
        }
    );
    assert_eq!(
        priced.amount_basis(),
        AmountBasis::Gross {
            usd_micros: 12_500_000
        }
    );
    let amount = priced_amount(priced)?;
    assert_eq!(amount, "12.500000");
    let finding = ws303_finding(CheckId::S3VersionAccumulation, subject, source, priced)?;
    let view = view_for(&finding, &key, source, SectionStatus::Complete)?;

    // Valid: both the envelope and CSV amount come from monthly_savings.
    let valid = recommendation(&view, priced, Some(&amount), "USD", BillingPeriod::Monthly)?;
    let safe = safe_report(&view, true)?;
    let valid_csv = encode_savings_csv(&view, &safe, &[valid])?;
    assert_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},12.500000,USD,monthly,known\r\n")
    );
    assert_eq!(
        recommendation(&view, priced, Some(&amount), "USD", BillingPeriod::Hourly,),
        Err(ProjectionError::UnsupportedBillingPeriod)
    );
    let unchanged_period_input = SavingsRecommendationInput::new(
        view.findings().next().ok_or("missing WS303 finding")?,
        Some(&amount),
        "USD",
        BillingPeriod::Hourly,
    )?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[unchanged_period_input])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},12.500000,USD,hourly,known\r\n")
    );
    assert_eq!(
        recommendation(
            &view,
            priced,
            Some("12.500001"),
            "USD",
            BillingPeriod::Monthly
        ),
        Err(ProjectionError::AmountMismatch)
    );
    let exact_fraction = recommendation(
        &view,
        priced,
        Some("12.5000000"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        exact_fraction.amount().map(|value| value.as_str()),
        Some("12.5000000")
    );

    // Adverse immediately after valid: removing the observed count makes only
    // this ID unknown and publishes no amount or stale successful row.
    let missing_count = BucketEvidence {
        noncurrent_version_count: None,
        ..versioned_bucket(20_000, 1_250_000)
    };
    let rejected = production_assessment(
        CheckId::S3VersionAccumulation,
        missing_count,
        resolved_rates(),
        subject,
    );
    assert_eq!(
        rejected.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let rejected_finding =
        ws303_finding(CheckId::S3VersionAccumulation, subject, source, rejected)?;
    let rejected_view = view_for(&rejected_finding, &key, source, SectionStatus::Partial)?;
    let rejected_row = recommendation(
        &rejected_view,
        rejected,
        Some("9.00"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert!(rejected_row.amount().is_none());
    let rejected_safe = safe_report(&rejected_view, true)?;
    assert_eq!(
        encode_savings_csv(&rejected_view, &rejected_safe, &[rejected_row])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    // An active counterexample is not a match and has no priced component.
    let managed = BucketEvidence {
        has_noncurrent_expiration_rule: Some(true),
        ..versioned_bucket(20_000, 1_250_000)
    };
    let counterexample = production_assessment(
        CheckId::S3VersionAccumulation,
        managed,
        resolved_rates(),
        subject,
    );
    assert_eq!(counterexample.classification(), Classification::NotEligible);
    assert_eq!(priced_micros(counterexample)?, None);

    // Rejected: lowercase currency fails closed inside the input constructor.
    assert_eq!(
        recommendation(&view, priced, Some(&amount), "usd", BillingPeriod::Monthly),
        Err(ProjectionError::Input(SavingsInputError::InvalidCurrency))
    );

    // Differing classifier input produces a different bound amount and row.
    let differing = production_assessment(
        CheckId::S3VersionAccumulation,
        versioned_bucket(20_000, 1_000_000),
        resolved_rates(),
        subject,
    );
    // 10_000_000 USD micros/month formats as 10.000000 USD/month.
    assert_eq!(
        differing.classification(),
        Classification::Priced {
            monthly_savings: 10_000_000
        }
    );
    let differing_amount = priced_amount(differing)?;
    assert_eq!(differing_amount, "10.000000");
    assert_ne!(differing_amount, amount);
    let differing_finding =
        ws303_finding(CheckId::S3VersionAccumulation, subject, source, differing)?;
    let differing_view = view_for(&differing_finding, &key, source, SectionStatus::Complete)?;
    assert_eq!(
        recommendation(
            &differing_view,
            priced,
            Some(&amount),
            "USD",
            BillingPeriod::Monthly
        ),
        Err(ProjectionError::BasisMismatch)
    );
    let differing_row = recommendation(
        &differing_view,
        differing,
        Some(&differing_amount),
        "USD",
        BillingPeriod::Monthly,
    )?;
    let differing_safe = safe_report(&differing_view, true)?;
    assert_eq!(
        encode_savings_csv(&differing_view, &differing_safe, &[differing_row])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},10.000000,USD,monthly,known\r\n")
    );

    // Rejected at the public projection boundary: the differing finding has
    // the same stable identity but a different amount envelope, so it cannot
    // bind into the original view/report pair.
    assert_eq!(
        encode_savings_csv(&view, &safe, &[differing_row]),
        Err(SavingsProjectionError::UnboundEvidence)
    );

    // Recovered: the same evidence re-projects the identical row after the
    // rejections; no stale state leaks across calls.
    let recovered = recommendation(&view, priced, Some(&amount), "USD", BillingPeriod::Monthly)?;
    assert_eq!(encode_savings_csv(&view, &safe, &[recovered])?, valid_csv,);

    // Equal AmountBasis is not sufficient: assessments cannot be swapped
    // across rule IDs or subjects, and period is independently bound.
    let wrong_check = assess(
        CheckId::S3ColdStandardObjects,
        cold_bucket(COLD_DAYS_THRESHOLD, 1_250_000),
        resolved_rates(),
        subject,
        19,
        VERSION_COUNT_THRESHOLD,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    )?;
    assert_eq!(wrong_check.amount_basis(), priced.amount_basis());
    assert_eq!(
        recommendation(
            &view,
            wrong_check,
            Some(&amount),
            "USD",
            BillingPeriod::Monthly
        ),
        Err(ProjectionError::FindingMismatch)
    );
    let wrong_subject = assess(
        CheckId::S3VersionAccumulation,
        versioned_bucket(20_000, 1_250_000),
        resolved_rates(),
        b"ws303-another-bucket",
        19,
        VERSION_COUNT_THRESHOLD,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    )?;
    assert_eq!(wrong_subject.amount_basis(), priced.amount_basis());
    assert_eq!(
        recommendation(
            &view,
            wrong_subject,
            Some(&amount),
            "USD",
            BillingPeriod::Monthly
        ),
        Err(ProjectionError::FindingMismatch)
    );
    let wrong_period = assess(
        CheckId::S3VersionAccumulation,
        versioned_bucket(20_000, 1_250_000),
        resolved_rates(),
        subject,
        20,
        VERSION_COUNT_THRESHOLD,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    )?;
    assert_eq!(wrong_period.amount_basis(), priced.amount_basis());
    assert_eq!(
        recommendation(
            &view,
            wrong_period,
            Some(&amount),
            "USD",
            BillingPeriod::Monthly
        ),
        Err(ProjectionError::FindingMismatch)
    );

    // Recovery is still possible after the binding rejections.
    let recovered_again =
        recommendation(&view, priced, Some(&amount), "USD", BillingPeriod::Monthly)?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recovered_again])?,
        valid_csv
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
    );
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
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    assert!(!csv.contains(",0,"));
    // Consent cannot turn an unpriced finding into a known-price row.
    let supplied = recommendation(
        &view,
        unknown_classification,
        Some("9.00"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert!(supplied.amount().is_none());
    assert_eq!(
        encode_savings_csv(&view, &consented, &[supplied])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    // Withheld consent hides the supplied amount too.
    let withheld = safe_report(&view, false)?;
    assert_eq!(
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
    let cold_evidence = BucketEvidence {
        versioning: Versioning::Disabled,
        noncurrent_version_count: None,
        noncurrent_version_bytes_gib: None,
        standard_object_bytes_gib: Some(1_000),
        days_since_last_access: Some(90),
        has_noncurrent_expiration_rule: None,
        has_cold_transition_rule: Some(false),
        retention_protection: Some(false),
    };
    let cold_classification = production_assessment(
        CheckId::S3ColdStandardObjects,
        cold_evidence,
        resolved_rates(),
        subject,
    );
    // 10_000 USD micros/month formats as 0.010000 USD/month.
    assert_eq!(
        cold_classification.classification(),
        Classification::Priced {
            monthly_savings: 10_000
        }
    );
    let amount = priced_amount(cold_classification)?;
    assert_eq!(amount, "0.010000");
    let finding = ws303_finding(
        CheckId::S3ColdStandardObjects,
        subject,
        source,
        cold_classification,
    )?;
    let view = view_for(&finding, &key, source, SectionStatus::Complete)?;
    let row = recommendation(
        &view,
        cold_classification,
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )?;
    let safe = safe_report(&view, true)?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[row])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},0.010000,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn cold_standard_valid_then_rejected_then_recovered_projects_the_same_row()
-> Result<(), Box<dyn Error>> {
    let subject = b"ws303-cold-recovery-bucket";
    let key = bucket_key("ws303-cold-recovery-bucket")?;
    let source = b"cur://ws303-cold-recovery";
    let evidence = cold_bucket(COLD_DAYS_THRESHOLD, 1_000);
    let priced = production_assessment(
        CheckId::S3ColdStandardObjects,
        evidence,
        resolved_rates(),
        subject,
    );
    assert_eq!(
        priced.classification(),
        Classification::Priced {
            monthly_savings: 10_000
        }
    );
    let amount = priced_amount(priced)?;
    let finding = ws303_finding(CheckId::S3ColdStandardObjects, subject, source, priced)?;
    assert_eq!(
        finding.rule_id(),
        CheckId::S3ColdStandardObjects.as_str().as_bytes()
    );
    let view = view_for(&finding, &key, source, SectionStatus::Complete)?;
    let valid = recommendation(&view, priced, Some(&amount), "USD", BillingPeriod::Monthly)?;
    let safe = safe_report(&view, true)?;
    let valid_csv = encode_savings_csv(&view, &safe, &[valid])?;
    assert_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},0.010000,USD,monthly,known\r\n")
    );

    // Remove the observation interval immediately after the valid case.
    let missing_interval = BucketEvidence {
        days_since_last_access: None,
        ..evidence
    };
    let rejected = production_assessment(
        CheckId::S3ColdStandardObjects,
        missing_interval,
        resolved_rates(),
        subject,
    );
    assert_eq!(
        rejected.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let rejected_finding =
        ws303_finding(CheckId::S3ColdStandardObjects, subject, source, rejected)?;
    let rejected_view = view_for(&rejected_finding, &key, source, SectionStatus::Partial)?;
    let rejected_row = recommendation(
        &rejected_view,
        rejected,
        Some("9.00"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert!(rejected_row.amount().is_none());
    let rejected_safe = safe_report(&rejected_view, true)?;
    assert_eq!(
        encode_savings_csv(&rejected_view, &rejected_safe, &[rejected_row])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let unknown_transition = BucketEvidence {
        has_cold_transition_rule: None,
        ..evidence
    };
    let missing_scope = production_assessment(
        CheckId::S3ColdStandardObjects,
        unknown_transition,
        resolved_rates(),
        subject,
    );
    assert_eq!(
        missing_scope.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    assert_eq!(missing_scope.amount_basis(), AmountBasis::Absent);
    let missing_scope_finding = ws303_finding(
        CheckId::S3ColdStandardObjects,
        subject,
        source,
        missing_scope,
    )?;
    let missing_scope_view =
        view_for(&missing_scope_finding, &key, source, SectionStatus::Partial)?;
    let missing_scope_recommendation = recommendation(
        &missing_scope_view,
        missing_scope,
        Some("9.00"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert!(missing_scope_recommendation.amount().is_none());
    let missing_scope_safe = safe_report(&missing_scope_view, true)?;
    assert_eq!(
        encode_savings_csv(
            &missing_scope_view,
            &missing_scope_safe,
            &[missing_scope_recommendation],
        )?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    let managed = BucketEvidence {
        has_cold_transition_rule: Some(true),
        ..evidence
    };
    let counterexample = production_assessment(
        CheckId::S3ColdStandardObjects,
        managed,
        resolved_rates(),
        subject,
    );
    assert_eq!(counterexample.classification(), Classification::NotEligible);
    assert_eq!(priced_micros(counterexample)?, None);

    let recovered = recommendation(&view, priced, Some(&amount), "USD", BillingPeriod::Monthly)?;
    assert_eq!(encode_savings_csv(&view, &safe, &[recovered])?, valid_csv);
    Ok(())
}

#[test]
fn public_thresholds_and_duplicate_evidence_project_one_row_per_subject_and_id()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            CheckId::S3VersionAccumulation,
            "ws303-version-threshold",
            "cur://ws303-version-threshold",
            versioned_bucket(VERSION_COUNT_THRESHOLD - 1, 500),
            versioned_bucket(VERSION_COUNT_THRESHOLD, 500),
            VERSION_COUNT_THRESHOLD - 1,
            5_000,
            "0.005000",
        ),
        (
            CheckId::S3ColdStandardObjects,
            "ws303-cold-threshold",
            "cur://ws303-cold-threshold",
            cold_bucket(COLD_DAYS_THRESHOLD - 1, 400),
            cold_bucket(COLD_DAYS_THRESHOLD, 400),
            COLD_DAYS_THRESHOLD - 1,
            4_000,
            "0.004000",
        ),
    ];
    for (check, subject, source, below_evidence, at_evidence, below_signal, micros, expected) in
        cases
    {
        let below =
            production_assessment(check, below_evidence, resolved_rates(), subject.as_bytes());
        assert_eq!(
            below.classification(),
            Classification::BelowThreshold {
                signal: below_signal
            }
        );
        assert_eq!(priced_micros(below)?, None);

        let at = production_assessment(check, at_evidence, resolved_rates(), subject.as_bytes());
        assert_eq!(
            at.classification(),
            Classification::Priced {
                monthly_savings: micros
            }
        );
        let amount = priced_amount(at)?;
        assert_eq!(amount, expected);
        let finding = ws303_finding(check, subject.as_bytes(), source.as_bytes(), at)?;
        assert_eq!(finding.rule_id(), check.as_str().as_bytes());

        // Record the same evidence twice through the production deduplicating
        // adapter, then consume its single entry through rows and CSV.
        let mut log = FindingLog::new();
        assert_eq!(log.record(&finding)?, DedupOutcome::Added);
        assert!(matches!(
            log.record(&finding)?,
            DedupOutcome::Duplicate { .. }
        ));
        assert_eq!(log.len(), 1);
        let findings = log.entries().iter().collect::<Vec<_>>();
        let key = bucket_key(subject)?;
        let view = view_for_findings(&findings, &key, source.as_bytes(), SectionStatus::Complete)?;
        let row = recommendation(&view, at, Some(&amount), "USD", BillingPeriod::Monthly)?;
        let safe = safe_report(&view, true)?;
        if check == CheckId::S3VersionAccumulation {
            assert_eq!(amount, "0.005000");
            assert_eq!(
                recommendation(&view, at, Some(&amount), "USD", BillingPeriod::Hourly),
                Err(ProjectionError::UnsupportedBillingPeriod)
            );
        }
        let recommendations = [row];
        let mut projected = rows(&view, &safe, &recommendations)?;
        let projected_row = projected.next().ok_or("missing projected ws303 row")?;
        assert_eq!(projected_row.finding_id(), finding.stable_id());
        assert_eq!(
            projected_row.evidence_reference(),
            finding.selected_provenance().evidence_reference()
        );
        assert!(projected.next().is_none());
        assert_eq!(
            encode_savings_csv(&view, &safe, &recommendations)?,
            format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},{expected},USD,monthly,known\r\n")
        );
    }
    Ok(())
}

#[test]
fn positive_delta_below_savings_threshold_keeps_its_gross_basis() -> Result<(), Box<dyn Error>> {
    let subject = b"ws303-cold-below-savings-threshold";
    let key = bucket_key("ws303-cold-below-savings-threshold")?;
    let source = b"cur://ws303-cold-below-savings-threshold";
    // 1_000 GiB * (23 - 13) USD micros/GiB-month = 10_000 USD micros/month.
    let below = assess(
        CheckId::S3ColdStandardObjects,
        cold_bucket(COLD_DAYS_THRESHOLD, 1_000),
        resolved_rates(),
        subject,
        19,
        VERSION_COUNT_THRESHOLD,
        COLD_DAYS_THRESHOLD,
        10_001,
    )?;
    assert_eq!(
        below.classification(),
        Classification::BelowThreshold { signal: 10_000 }
    );
    assert_eq!(
        below.amount_basis(),
        AmountBasis::Gross { usd_micros: 10_000 }
    );
    let finding = ws303_finding(CheckId::S3ColdStandardObjects, subject, source, below)?;
    let view = view_for(&finding, &key, source, SectionStatus::Complete)?;
    let safe = safe_report(&view, true)?;
    let valid = recommendation(
        &view,
        below,
        Some("0.010000"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    let valid_csv = encode_savings_csv(&view, &safe, &[valid])?;
    assert_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},0.010000,USD,monthly,known\r\n")
    );
    assert_eq!(
        recommendation(
            &view,
            below,
            Some("0.010001"),
            "USD",
            BillingPeriod::Monthly
        ),
        Err(ProjectionError::AmountMismatch)
    );
    let recovered = recommendation(
        &view,
        below,
        Some("0.010000"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert_eq!(encode_savings_csv(&view, &safe, &[recovered])?, valid_csv);
    Ok(())
}

#[test]
fn known_zero_is_exact_and_an_early_zero_signal_stays_absent() -> Result<(), Box<dyn Error>> {
    let subject = b"ws303-cold-zero-bucket";
    let key = bucket_key("ws303-cold-zero-bucket")?;
    let source = b"cur://ws303-cold-zero";
    let equal_rates = Rates {
        standard_per_gib_month: Some(13),
        cold_per_gib_month: Some(13),
        ..resolved_rates()
    };
    let zero = production_assessment(
        CheckId::S3ColdStandardObjects,
        cold_bucket(COLD_DAYS_THRESHOLD, 1_000),
        equal_rates,
        subject,
    );
    assert_eq!(
        zero.classification(),
        Classification::BelowThreshold { signal: 0 }
    );
    assert_eq!(zero.amount_basis(), AmountBasis::KnownZero);
    let finding = ws303_finding(CheckId::S3ColdStandardObjects, subject, source, zero)?;
    let view = view_for(&finding, &key, source, SectionStatus::Complete)?;
    let safe = safe_report(&view, true)?;
    let valid = recommendation(&view, zero, Some("0.000000"), "USD", BillingPeriod::Monthly)?;
    assert_eq!(zero.check(), CheckId::S3ColdStandardObjects);
    assert_eq!(zero.subject_key(), subject);
    assert_eq!(zero.period(), finding.period());
    let valid_csv = encode_savings_csv(&view, &safe, &[valid])?;
    assert_eq!(
        valid_csv,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},0.000000,USD,monthly,known\r\n")
    );
    assert_eq!(
        recommendation(&view, zero, Some("0.000001"), "USD", BillingPeriod::Monthly),
        Err(ProjectionError::AmountMismatch)
    );
    let recovered = recommendation(&view, zero, Some("0.000000"), "USD", BillingPeriod::Monthly)?;
    assert_eq!(encode_savings_csv(&view, &safe, &[recovered])?, valid_csv);

    // A zero version count below the signal threshold is not a zero saving.
    let early = production_assessment(
        CheckId::S3VersionAccumulation,
        versioned_bucket(0, 500),
        resolved_rates(),
        subject,
    );
    assert_eq!(
        early.classification(),
        Classification::BelowThreshold { signal: 0 }
    );
    assert_eq!(early.amount_basis(), AmountBasis::Absent);
    let early_finding = ws303_finding(CheckId::S3VersionAccumulation, subject, source, early)?;
    let early_view = view_for(&early_finding, &key, source, SectionStatus::Partial)?;
    let early_row = recommendation(
        &early_view,
        early,
        Some("0.000000"),
        "USD",
        BillingPeriod::Monthly,
    )?;
    assert!(early_row.amount().is_none());
    let early_safe = safe_report(&early_view, true)?;
    assert_eq!(
        encode_savings_csv(&early_view, &early_safe, &[early_row])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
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
    );
    let finding = ws303_finding(CheckId::S3VersionAccumulation, subject, source, absent)?;
    let view = view_for(&finding, &key, source, SectionStatus::Partial)?;
    let recommendation = recommendation(&view, absent, None, "USD", BillingPeriod::Monthly)?;
    let safe = safe_report(&view, true)?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}{BUCKET_ACCOUNT},,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}
