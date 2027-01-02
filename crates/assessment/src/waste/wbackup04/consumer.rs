use std::collections::{HashMap, hash_map::Entry};

use inventory_core::inventory::ResourceKey;

use super::{
    CheckId, Classification, ClassificationInput, Protection, WARM_TIER_AGE_DAYS,
    WARM_TIER_MIN_MONTHLY, WarmTierEvidence, classify_for_publication, publication_monthly_savings,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode, StableId,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, FindingView, ResourceCoverageEvidence,
    ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, share_view};

pub const MAX_OBSERVATIONS: usize = 64;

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

fn check_key(check: CheckId) -> u8 {
    match check {
        CheckId::UnneededWarmTier => 0,
        CheckId::LegalHoldExcludedCleanup => 1,
    }
}

#[must_use]
pub fn policy(check: CheckId) -> &'static BackupPolicy {
    match check {
        CheckId::UnneededWarmTier => &WARM_TIER_POLICY,
        CheckId::LegalHoldExcludedCleanup => &LEGAL_HOLD_POLICY,
    }
}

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
    #[error("Backup observation dependency scope does not match the resource account")]
    DependencyScopeMismatch,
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
    classification: &Classification,
) -> Result<(AmountBasis, CoverageClass, ReasonCode, Option<String>), PublishError> {
    let monthly_savings = match publication_monthly_savings(classification) {
        Some(value) => value,
        None => {
            return Ok((
                AmountBasis::Absent,
                CoverageClass::NoCoverage,
                ReasonCode::FieldAbsent,
                None,
            ));
        }
    };
    let usd_micros = monthly_savings
        .checked_mul(10_000)
        .ok_or(PublishError::AmountOverflow)?;
    let converted_usd_micros =
        u64::try_from(usd_micros).map_err(|_| PublishError::AmountOverflow)?;
    let amount = format!("{}.{:02}", monthly_savings / 100, monthly_savings % 100);
    Ok((
        AmountBasis::Gross {
            usd_micros: converted_usd_micros,
        },
        CoverageClass::Fresh,
        ReasonCode::None,
        Some(amount),
    ))
}

fn prepare<'a>(observation: &BackupObservation<'a>) -> Result<Option<Prepared<'a>>, PublishError> {
    let policy = policy(observation.check);
    if observation.resource.kind.as_str() != policy.eligible_kind {
        return Ok(None);
    }
    let threshold = policy.threshold_minor_units.unwrap_or_default();

    let classification = classify_for_publication(&ClassificationInput {
        check: observation.check,
        evidence: observation.evidence,
        warm_rate: None,
        protection: observation.protection,
        lookback_days: observation.lookback_days,
        threshold,
    });
    if classification == Classification::NotEligible {
        return Ok(None);
    }
    let scope = observation
        .scope
        .ok_or(PublishError::MissingDependencyScope)?;
    let account = observation.resource.account.as_str().as_bytes();
    if scope.strip_prefix(b"aws/") != Some(account) {
        return Err(PublishError::DependencyScopeMismatch);
    }
    let (basis, coverage, reason, amount) = economic_effect(&classification)?;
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
        CheckId::UnneededWarmTier | CheckId::LegalHoldExcludedCleanup => {
            return Err(PublishError::EvidenceSourceMismatch);
        }
    };
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope)?,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis: basis,
    })?;
    let resource = observation.resource;
    let finding = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: observation.check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: resource.id.as_str().as_bytes(),
        evidence_source: source,
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        envelope,
    })?;
    Ok(Some(Prepared {
        observation: *observation,
        classification,
        finding,
        amount,
    }))
}

pub fn publish<'a>(
    observations: &[BackupObservation<'a>],
    redaction: &RedactionPolicy<'_>,
) -> Result<BackupPublication<'a>, PublishError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(PublishError::TooManyObservations);
    }
    let mut seen: HashMap<(u8, &ResourceKey), BackupObservation<'a>> = HashMap::new();
    seen.try_reserve(observations.len())
        .map_err(|_| PublishError::Allocation)?;
    let mut prepared = bounded_vec(observations.len())?;
    for &observation in observations {
        let key = (check_key(observation.check), observation.resource);
        if let Some(previous) = seen.get(&key) {
            if *previous == observation {
                continue;
            }
            return Err(PublishError::ConflictingDuplicate);
        }
        seen.insert(key, observation);
        if let Some(item) = prepare(&observation)? {
            prepared.push(item);
        }
    }
    publish_prepared(prepared, redaction)
}

fn push_coverage<'a>(
    coverage: &mut Vec<ResourceCoverageEvidence<'a>>,
    observation: &BackupObservation<'a>,
) {
    if coverage
        .iter()
        .any(|entry| entry.resource() == observation.resource)
    {
        return;
    }
    coverage.push(ResourceCoverageEvidence::new(
        observation.resource,
        Eligibility::Eligible,
        true,
        observation.source,
    ));
}

fn build_view<'view, 'data: 'view>(
    prepared: &'view [Prepared<'data>],
) -> Result<AssessmentView<'view>, PublishError> {
    let mut builder = ViewBuilder::new();
    let observed_at_ms = prepared.iter().fold(0, |latest, item| {
        latest.max(item.observation.observed_at_ms)
    });
    for check in CheckId::ALL {
        let policy_items: Vec<&Prepared<'data>> = prepared
            .iter()
            .filter(|item| item.observation.check == check)
            .collect();
        if policy_items.is_empty() {
            continue;
        }
        let mut findings = bounded_vec(policy_items.len())?;
        let mut bindings = bounded_vec(policy_items.len())?;
        let mut coverage: Vec<ResourceCoverageEvidence<'view>> = bounded_vec(policy_items.len())?;
        let mut source_links = bounded_vec(policy_items.len())?;
        for item in policy_items {
            let observation = &item.observation;
            findings.push(&item.finding);
            bindings.push(FindingResourceBinding::new(
                &item.finding,
                observation.resource,
            ));
            source_links.push((observation.resource, observation.source));
            push_coverage(&mut coverage, observation);
        }
        let eligible =
            u32::try_from(coverage.len()).map_err(|_| PublishError::TooManyObservations)?;
        let id = match check {
            CheckId::UnneededWarmTier => "wbackup04.warm",
            CheckId::LegalHoldExcludedCleanup => "wbackup04.hold",
        };
        builder.add_section_with_finding_resources(
            SectionInput {
                id,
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
    }
    Ok(builder.finish())
}

fn index_findings<'a>(
    view: &AssessmentView<'a>,
    capacity: usize,
) -> Result<HashMap<StableId, Vec<FindingView<'a>>>, PublishError> {
    let mut finding_index = HashMap::<StableId, Vec<FindingView<'a>>>::new();
    finding_index
        .try_reserve(capacity)
        .map_err(|_| PublishError::Allocation)?;
    for candidate in view.findings() {
        match finding_index.entry(candidate.stable_id()) {
            Entry::Occupied(mut entry) => {
                entry
                    .get_mut()
                    .try_reserve(1)
                    .map_err(|_| PublishError::Allocation)?;
                entry.get_mut().push(candidate);
            }
            Entry::Vacant(entry) => {
                let mut candidates = bounded_vec(1)?;
                candidates.push(candidate);
                entry.insert(candidates);
            }
        }
    }
    Ok(finding_index)
}

fn encode_publication_savings<'a>(
    view: &AssessmentView<'a>,
    prepared: &[Prepared<'a>],
    finding_index: &HashMap<StableId, Vec<FindingView<'a>>>,
    redaction: &RedactionPolicy<'_>,
) -> Result<String, PublishError> {
    let mut recommendations = bounded_vec(prepared.len())?;
    for item in prepared {
        let bound = finding_index
            .get(&item.finding.stable_id())
            .into_iter()
            .flat_map(|candidates| candidates.iter().copied())
            .find(|candidate| {
                candidate.finding() == &item.finding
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
    let safe = share_view(view, redaction)?;
    encode_savings_csv(view, &safe, &recommendations).map_err(PublishError::from)
}

fn materialize_items<'a>(prepared: Vec<Prepared<'a>>) -> Result<Vec<BackupItem<'a>>, PublishError> {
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
    Ok(items)
}

fn publish_prepared<'a>(
    prepared: Vec<Prepared<'a>>,
    redaction: &RedactionPolicy<'_>,
) -> Result<BackupPublication<'a>, PublishError> {
    let view = build_view(&prepared)?;
    let finding_index = index_findings(&view, prepared.len())?;
    let savings_csv = encode_publication_savings(&view, &prepared, &finding_index, redaction)?;
    drop(view);
    let items = materialize_items(prepared)?;
    Ok(BackupPublication { items, savings_csv })
}
