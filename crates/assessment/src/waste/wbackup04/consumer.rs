//! Production Backup classification → finding/view → savings CSV boundary.
//!
//! The caller supplies deployed Backup observations. This module owns all
//! projection state, so an error cannot publish a prefix or reuse an earlier
//! successful result. Exact duplicate observations are idempotent; conflicting
//! observations for the same subject and check are rejected.

use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};

use super::{
    CheckId, Classification, Protection, WARM_TIER_AGE_DAYS, WARM_TIER_MIN_MONTHLY,
    WarmTierEvidence, classify,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode, StableId,
};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, share_view};

pub const MAX_OBSERVATIONS: usize = 64;

/// Static policy metadata for the two independent Backup checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub evidenced_signal: &'static str,
    pub quantity_units: &'static str,
    pub rate_units: &'static str,
    pub threshold_minor_units: Option<i128>,
    pub lookback_days: Option<i64>,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

pub static WARM_TIER_POLICY: BackupPolicy = BackupPolicy {
    check: CheckId::UnneededWarmTier,
    eligible_kind: "AWS::Backup::RecoveryPoint",
    aws_source: "aws.backup.describe_recovery_point",
    evidenced_signal: "BackupSizeInBytes on a warm recovery point with cold-transition configuration; at least 90 days observed",
    quantity_units: "bytes",
    rate_units: "bytes per GiB-month; not priced: no mapped AWS Backup offer supplies a scoped USD rate or effective date",
    threshold_minor_units: Some(WARM_TIER_MIN_MONTHLY),
    lookback_days: Some(WARM_TIER_AGE_DAYS),
    exclusions: "active retention, legal hold, Vault Lock, or unknown protection",
    remediation: "transition the proven warm-tier quantity to cold storage",
};

pub static LEGAL_HOLD_POLICY: BackupPolicy = BackupPolicy {
    check: CheckId::LegalHoldExcludedCleanup,
    eligible_kind: "AWS::Backup::RecoveryPoint",
    aws_source: "aws.backup.describe_recovery_point+aws.backup.get_legal_hold",
    evidenced_signal: "otherwise cleanup-eligible recovery point whose linked GetLegalHold reports active LegalHoldStatus",
    quantity_units: "not applicable",
    rate_units: "not applicable; no billing quantity is inferred",
    threshold_minor_units: None,
    lookback_days: None,
    exclusions: "legal hold, Vault Lock, active retention, or unknown protection",
    remediation: "none; preservation blocks cleanup until the hold is released",
};

pub static POLICIES: [&BackupPolicy; 2] = [&WARM_TIER_POLICY, &LEGAL_HOLD_POLICY];

pub fn policy(check: CheckId) -> &'static BackupPolicy {
    match check {
        CheckId::UnneededWarmTier => &WARM_TIER_POLICY,
        CheckId::LegalHoldExcludedCleanup => &LEGAL_HOLD_POLICY,
    }
}

/// One deployed Backup observation. `lookback_days <= 0` represents a missing
/// observation interval; `scope == None` represents a missing dependency scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupObservation<'a> {
    pub resource: &'a ResourceKey,
    pub check: CheckId,
    pub scope: Option<&'a [u8]>,
    pub source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    pub evidence: WarmTierEvidence,
    pub protection: Protection,
    pub lookback_days: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupItem<'a> {
    pub subject: &'a ResourceKey,
    pub check: CheckId,
    pub rule_id: Vec<u8>,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub evidence_source: Vec<u8>,
    pub signal: WarmTierEvidence,
    pub classification: Classification,
    pub amount_basis: AmountBasis,
    pub amount: Option<String>,
    pub remediation: Option<&'static str>,
    pub policy: &'static BackupPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupPublication<'a> {
    pub items: Vec<BackupItem<'a>>,
    pub savings_csv: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PublishError {
    #[error("Backup observation count exceeds {MAX_OBSERVATIONS}")]
    TooManyObservations,
    #[error("Backup observation dependency scope is missing")]
    MissingDependencyScope,
    #[error("Backup observation source does not match the policy evidence contract")]
    EvidenceSourceMismatch,
    #[error("conflicting evidence for the same Backup subject and check")]
    ConflictingDuplicate,
    #[error("priced Backup amount exceeds the public USD representation")]
    AmountOverflow,
    #[error("Backup publication allocation failed")]
    Allocation,
    #[error("Backup finding is not bound in its assessment view")]
    UnboundFinding,
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error(transparent)]
    View(#[from] ViewError),
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
    #[error(transparent)]
    SavingsProjection(#[from] SavingsProjectionError),
    #[error(transparent)]
    Redaction(#[from] RedactionError),
}

struct Prepared<'a> {
    observation: BackupObservation<'a>,
    classification: Classification,
    finding: Finding,
    amount: Option<String>,
}

fn bounded_vec<T>(capacity: usize) -> Result<Vec<T>, PublishError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(capacity)
        .map_err(|_| PublishError::Allocation)?;
    Ok(values)
}

fn economic_effect(
    classification: Classification,
) -> Result<(AmountBasis, CoverageClass, ReasonCode, Option<String>), PublishError> {
    match classification {
        Classification::Priced { monthly_savings } if monthly_savings > 0 => {
            let usd_micros = monthly_savings
                .checked_mul(10_000)
                .ok_or(PublishError::AmountOverflow)?;
            let usd_micros = u64::try_from(usd_micros).map_err(|_| PublishError::AmountOverflow)?;
            let amount = format!("{}.{:02}", monthly_savings / 100, monthly_savings % 100);
            Ok((
                AmountBasis::Gross { usd_micros },
                CoverageClass::Fresh,
                ReasonCode::None,
                Some(amount),
            ))
        }
        Classification::Priced { .. } => Ok((
            AmountBasis::Absent,
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            None,
        )),
        _ => Ok((
            AmountBasis::Absent,
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            None,
        )),
    }
}

fn prepare<'a>(observation: BackupObservation<'a>) -> Result<Option<Prepared<'a>>, PublishError> {
    let policy = policy(observation.check);
    if observation.resource.kind.as_str() != policy.eligible_kind {
        return Ok(None);
    }
    let threshold = match policy.threshold_minor_units {
        Some(value) => value,
        None => 0,
    };
    // No AWS Backup price offer is mapped to this evidence contract. Do not
    // accept a caller-supplied scalar as authority to publish a USD claim.
    let classification = classify(
        observation.check,
        observation.evidence,
        None,
        observation.protection,
        observation.lookback_days,
        threshold,
    );
    let classification = match (observation.check, observation.evidence, classification) {
        (
            CheckId::UnneededWarmTier,
            WarmTierEvidence::Standard { .. },
            Classification::Priced { .. } | Classification::BelowThreshold { .. },
        )
        | (
            CheckId::UnneededWarmTier,
            WarmTierEvidence::Standard { .. },
            Classification::NotAssessed(crate::waste::wbackup04::NotAssessedReason::MissingRate),
        ) => Classification::NotAssessed(
            crate::waste::wbackup04::NotAssessedReason::PriceOfferUnavailable,
        ),
        (_, _, result) => result,
    };
    if classification == Classification::NotEligible {
        return Ok(None);
    }
    let scope = observation
        .scope
        .ok_or(PublishError::MissingDependencyScope)?;
    let (basis, coverage, reason, amount) = economic_effect(classification)?;
    let source = match observation.check {
        CheckId::UnneededWarmTier
            if observation.source == WARM_TIER_POLICY.aws_source.as_bytes() =>
        {
            observation.source
        }
        CheckId::LegalHoldExcludedCleanup
            if observation.source == LEGAL_HOLD_POLICY.aws_source.as_bytes() =>
        {
            observation.source
        }
        _ => return Err(PublishError::EvidenceSourceMismatch),
    };
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope)?,
        coverage,
        reason,
        observation.observed_at_ms,
        1000,
        basis,
    )?;
    let resource = observation.resource;
    let finding = Finding::new(
        observation.check.as_str().as_bytes(),
        b"1",
        resource.id.as_str().as_bytes(),
        source,
        observation.evidence_reference,
        observation.period,
        envelope,
    )?;
    Ok(Some(Prepared {
        observation,
        classification,
        finding,
        amount,
    }))
}

fn same_subject(left: &BackupObservation<'_>, right: &BackupObservation<'_>) -> bool {
    left.check == right.check && left.resource == right.resource
}

/// Classify and atomically project a bounded batch through the real Finding,
/// AssessmentView, share-safe report, and savings CSV consumers.
pub fn publish<'a>(
    observations: &[BackupObservation<'a>],
) -> Result<BackupPublication<'a>, PublishError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(PublishError::TooManyObservations);
    }
    let mut seen = bounded_vec(observations.len())?;
    let mut prepared = bounded_vec(observations.len())?;
    for &observation in observations {
        if let Some(previous) = seen
            .iter()
            .find(|previous| same_subject(previous, &observation))
        {
            if *previous == observation {
                continue;
            }
            return Err(PublishError::ConflictingDuplicate);
        }
        seen.push(observation);
        if let Some(item) = prepare(observation)? {
            prepared.push(item);
        }
    }
    publish_prepared(prepared)
}

fn publish_prepared<'a>(
    prepared: Vec<Prepared<'a>>,
) -> Result<BackupPublication<'a>, PublishError> {
    let mut findings = bounded_vec(prepared.len())?;
    let mut bindings = bounded_vec(prepared.len())?;
    let mut coverage = bounded_vec(prepared.len())?;
    let mut source_links = bounded_vec(prepared.len())?;
    for item in &prepared {
        let observation = item.observation;
        findings.push(&item.finding);
        bindings.push(FindingResourceBinding::new(
            &item.finding,
            observation.resource,
        ));
        source_links.push((observation.resource, observation.source));
        if !coverage
            .iter()
            .any(|entry| entry.resource() == observation.resource)
        {
            coverage.push(ResourceCoverageEvidence::new(
                observation.resource,
                Eligibility::Eligible,
                true,
                observation.source,
            ));
        }
    }
    let eligible = u32::try_from(coverage.len()).map_err(|_| PublishError::TooManyObservations)?;
    let observed_at_ms = prepared.iter().fold(0, |latest, item| {
        latest.max(item.observation.observed_at_ms)
    });
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wbackup04",
            status: SectionStatus::Partial,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible,
                observed: eligible,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let mut recommendations = bounded_vec(prepared.len())?;
    for item in &prepared {
        let bound = view
            .findings()
            .find(|candidate| {
                candidate.stable_id() == item.finding.stable_id()
                    && candidate.finding() == &item.finding
                    && candidate.resource() == item.observation.resource
            })
            .ok_or(PublishError::UnboundFinding)?;
        recommendations.push(SavingsRecommendationInput::new(
            bound,
            item.amount.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )?);
    }
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let redaction = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &redaction)?;
    let savings_csv = encode_savings_csv(&view, &safe, &recommendations)?;
    drop(recommendations);
    drop(safe);
    drop(view);
    drop(source_links);
    drop(coverage);
    drop(bindings);
    drop(findings);

    let mut items = bounded_vec(prepared.len())?;
    for item in prepared {
        let policy = policy(item.observation.check);
        let remediation = match (item.observation.check, item.classification) {
            (CheckId::UnneededWarmTier, Classification::Priced { .. }) => Some(policy.remediation),
            _ => None,
        };
        items.push(BackupItem {
            subject: item.observation.resource,
            check: item.observation.check,
            rule_id: item.finding.rule_id().to_vec(),
            stable_id: item.finding.stable_id(),
            evidence_reference: item.finding.selected_provenance().evidence_reference(),
            evidence_source: item.finding.selected_provenance().source().to_vec(),
            signal: item.observation.evidence,
            classification: item.classification,
            amount_basis: item.finding.envelope().amount_basis(),
            amount: item.amount,
            remediation,
            policy,
        });
    }
    Ok(BackupPublication { items, savings_csv })
}
