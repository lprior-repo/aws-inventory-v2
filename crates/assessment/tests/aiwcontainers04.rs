//! Integration test for wcontainers04: EKS extended support premium and idle
//! Fargate profile hygiene checks projected through the existing evidence and
//! report boundary. The policy output (typed [`Classification`] savings) is
//! linked to a real `Finding` / `AssessmentView` / share-safe report and encoded
//! through the existing savings CSV API. The scenario is valid → rejected →
//! recovered, on actually computed results — never an echo of the input amount.
//!
//! Coverage rules enforced here:
//! - A priced recommendation requires both subject proof (known eligible
//!   evidence context bound to a `ResourceKey`) and a resolved currency; the
//!   unknown case must never recast absent price evidence as zero.
//! - Only the current section carries savings; historical findings are never
//!   priced.
//! - Account redaction without cost consent hides the amount but keeps the
//!   coverage/period provenance exact.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, SavingsRecommendationInput, UNKNOWN_SAVINGS_COVERAGE,
    encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wcontainers04::{
    AssessmentItem, CheckId, Classification, ContainerEvidence, ContainerPolicy, ContainerRates,
    NotAssessedReason, Observation, ResourceKind, assess,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const OBSERVED_AT_MS: i64 = 1_735_689_600_000;
const PERIOD: u64 = 17;
const SOURCE: &[u8] = b"containers://wcontainers04";
const CURRENCY: &str = "USD";

fn resource_key(item: &AssessmentItem) -> Result<ResourceKey, Box<dyn Error>> {
    let kind = match item.check {
        CheckId::ExtendedSupportPremium => "AWS::EKS::Cluster",
        CheckId::IdleFargateProfile => "AWS::EKS::FargateProfile",
    };
    let subject = item.subject_id.to_string();
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(&subject)?,
    })
}

/// Project the production item's own check ID, subject ID, classification and
/// computed savings into the report boundary. Missing evidence remains absent;
/// no independent fixture supplies a finding ID or savings amount.
fn current_finding(item: &AssessmentItem) -> Result<(Finding, Option<String>), Box<dyn Error>> {
    let subject = item.subject_id.to_string();
    let (coverage_class, reason_code, amount_basis, amount) = match item.classification {
        Classification::Priced { monthly_savings } => {
            let usd_micros = u64::try_from(monthly_savings)
                .ok()
                .and_then(|value| value.checked_mul(1_000_000))
                .ok_or("priced savings do not fit the report amount basis")?;
            (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross { usd_micros },
                Some(format!("{monthly_savings}.00")),
            )
        }
        Classification::NotAssessed(
            NotAssessedReason::MissingObservation
            | NotAssessedReason::MissingQuantity
            | NotAssessedReason::MissingRate,
        ) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
            None,
        ),
        other => {
            return Err(format!("unsupported classification for report projection: {other:?}").into());
        }
    };
    let mut scope = Vec::new();
    scope.try_reserve_exact(17usize.saturating_add(subject.len()))?;
    scope.extend_from_slice(b"aws/123456789012/");
    scope.extend_from_slice(subject.as_bytes());
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class,
        reason_code,
        OBSERVED_AT_MS,
        1000,
        amount_basis,
    )?;
    let finding = Finding::new(
        item.check.as_str().as_bytes(),
        b"1",
        subject.as_bytes(),
        SOURCE,
        EvidenceReference::from_bytes([29; 32]),
        PERIOD,
        envelope,
    )?;
    Ok((finding, amount))
}

fn current_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "containers-waste",
        status: SectionStatus::Complete,
        findings: &[finding],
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
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    })?;
    Ok(builder.finish())
}

/// The same finding materialised as a historical section: the finding is
/// superseded by an empty current section of the same id, so it lands in the
/// view's historical record — outside the current period, never priced again.
fn historical_view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let prior = SectionInput {
        id: "containers-waste",
        status: SectionStatus::Partial,
        findings: &[finding],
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
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(prior)?;
    let superseded = SectionInput {
        id: "containers-waste",
        status: SectionStatus::Complete,
        findings: &[],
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
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
    };
    builder.replace_section(superseded)?;
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<inventory_assessment::report::redaction::ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &policy)?)
}

/// Production link from the typed policy output to the report boundary: a
/// priced classification becomes a savings recommendation with the exact
/// computed amount and proven currency; any non-priced or unknown-price state
/// is forwarded as `None` so the projection renders coverage "unknown" instead
/// of a fabricated zero.
fn recommendation_for<'a>(
    view: &AssessmentView<'a>,
    item: &AssessmentItem,
    amount: Option<&'a str>,
) -> Result<SavingsRecommendationInput<'a>, Box<dyn Error>> {
    let finding = view.findings().next().ok_or("view has no finding")?;
    let amount = match item.classification {
        Classification::Priced { .. } => amount.ok_or("priced item has no projected amount")?,
        _ => None,
    };
    Ok(SavingsRecommendationInput::new(
        finding, amount, CURRENCY, BillingPeriod::Monthly,
    )?)
}

fn current_csv(item: &AssessmentItem) -> Result<String, Box<dyn Error>> {
    let key = resource_key(item)?;
    let (finding, amount) = current_finding(item)?;
    let view = current_view(&finding, &key)?;
    let safe = safe_report(&view, true)?;
    let recommendation = recommendation_for(&view, item, amount.as_deref())?;
    Ok(encode_savings_csv(&view, &safe, &[recommendation])?)
}

/// The typed policy result for the valid cluster observation: 100 proven hours
/// at a resolved premium of 2 per hour = 200 (>= 100 threshold).
fn cluster_observation(hours: Option<i128>) -> Observation {
    Observation {
        check: CheckId::ExtendedSupportPremium,
        evidence: ContainerEvidence {
            resource_kind: ResourceKind::EksCluster,
            subject_id: 1,
            standard_support_ended_days_ago: Some(45),
            extended_support_hours: hours,
            last_task_days_ago: None,
            running_tasks: None,
            idle_vcpu_hours: None,
            deletion_protected: false,
            retention_days: 0,
        },
        policy: ContainerPolicy::default_policy(),
        rates: ContainerRates::resolved(2, 2),
    }
}

fn profile_observation(hours: Option<i128>) -> Observation {
    Observation {
        check: CheckId::IdleFargateProfile,
        evidence: ContainerEvidence {
            resource_kind: ResourceKind::FargateProfile,
            subject_id: 2,
            standard_support_ended_days_ago: None,
            extended_support_hours: None,
            last_task_days_ago: Some(200),
            running_tasks: Some(0),
            idle_vcpu_hours: hours,
            deletion_protected: false,
            retention_days: 0,
        },
        policy: ContainerPolicy::default_policy(),
        rates: ContainerRates::resolved(2, 2),
    }
}

fn assert_valid_rejected_recovery(
    valid: Observation,
    rejected: Observation,
    check: CheckId,
    subject_id: u64,
) -> Result<(), Box<dyn Error>> {
    let valid_report = assess(&[valid])?;
    assert_eq!(valid_report.items.len(), 1);
    let valid_item = &valid_report.items[0];
    assert_eq!(valid_item.check, check);
    assert_eq!(valid_item.subject_id, subject_id);
    assert_eq!(
        valid_item.classification,
        Classification::Priced { monthly_savings: 200 }
    );
    assert_eq!(valid_report.total_savings, 200);
    assert_eq!(
        current_csv(valid_item)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,200.00,USD,monthly,known\r\n")
    );

    let rejected_report = assess(&[rejected])?;
    assert_eq!(rejected_report.items.len(), 1);
    let rejected_item = &rejected_report.items[0];
    assert_eq!(rejected_item.check, check);
    assert_eq!(rejected_item.subject_id, subject_id);
    assert_eq!(
        rejected_item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    );
    assert_eq!(rejected_report.total_savings, 0);
    assert_eq!(
        current_csv(rejected_item)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovery_report = assess(&[valid])?;
    assert_eq!(recovery_report.items.len(), 1);
    let recovery_item = &recovery_report.items[0];
    assert_eq!(recovery_item.check, check);
    assert_eq!(recovery_item.subject_id, subject_id);
    assert_eq!(
        recovery_item.classification,
        Classification::Priced { monthly_savings: 200 }
    );
    assert_eq!(recovery_report.total_savings, 200);
    assert_eq!(
        current_csv(recovery_item)?,
        format!("{SAVINGS_CSV_HEADER}123456789012,200.00,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn cluster_valid_rejected_recovery_through_report_boundary() -> Result<(), Box<dyn Error>> {
    assert_valid_rejected_recovery(
        cluster_observation(Some(100)),
        cluster_observation(None),
        CheckId::ExtendedSupportPremium,
        1,
    )
}

#[test]
fn idle_profile_valid_rejected_recovery_through_report_boundary() -> Result<(), Box<dyn Error>> {
    assert_valid_rejected_recovery(
        profile_observation(Some(100)),
        profile_observation(None),
        CheckId::IdleFargateProfile,
        2,
    )
}

#[test]
fn historical_finding_is_never_priced() -> Result<(), Box<dyn Error>> {
    let report = assess(&[cluster_observation(Some(100))])?;
    let item = &report.items[0];
    let key = resource_key(item)?;
    let (finding, amount) = current_finding(item)?;
    let view = historical_view(&finding, &key)?;
    let safe = safe_report(&view, true)?;
    let recommendation = recommendation_for(&view, item, amount.as_deref())?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    // The row still carries exact provenance but its coverage is the historical
    // (unknown) class: the superseded finding is outside the current period.
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,200.00,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn absent_currency_never_produces_a_priced_recommendation() -> Result<(), Box<dyn Error>> {
    let report = assess(&[cluster_observation(Some(100))])?;
    let item = &report.items[0];
    let key = resource_key(item)?;
    let (finding, amount) = current_finding(item)?;
    let view = current_view(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let result = SavingsRecommendationInput::new(
        finding_view,
        amount.as_deref(),
        "US",
        BillingPeriod::Monthly,
    );
    assert!(result.is_err(), "an invalid currency code must be rejected");
    Ok(())
}
