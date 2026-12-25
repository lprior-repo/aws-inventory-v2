use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, FindingLog, ObservationInput, ReasonCode, ResourceScope,
};
use inventory_core::inventory::ResourceKey;

use super::{CheckId, Classification};

/// Rule version for every idle observation this slice records.
pub const IDLE_RULE_VERSION: &[u8] = b"1";

/// Confidence attached to complete 30-day zero-activity evidence.
pub const IDLE_CONFIDENCE_PERMILLE: u16 = 900;

const CACHE_SOURCE: &[u8] =
    b"elasticache:DescribeCacheClusters+cache-node-processed-commands:Complete30d";
const REDSHIFT_SOURCE: &[u8] =
    b"redshift:DescribeClusters+queries_completed+database_connections:Complete30d";

const fn resource_kind_str(check: CheckId) -> &'static str {
    match check {
        CheckId::IdleElastiCacheCluster => "AWS::ElastiCache::CacheCluster",
        CheckId::IdleRedshiftCluster => "AWS::Redshift::Cluster",
    }
}

const fn evidence_source(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::IdleElastiCacheCluster => CACHE_SOURCE,
        CheckId::IdleRedshiftCluster => REDSHIFT_SOURCE,
    }
}

/// One classified cluster observation offered to the shared fact intake.
#[derive(Clone, Copy, Debug)]
pub struct Observation<'a> {
    pub check: CheckId,
    pub classification: &'a Classification,
    pub resource: &'a ResourceKey,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
}

/// What the shared fact intake did with an observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeOutcome {
    Published(DedupOutcome),
    NoFinding,
    NotAssessed(super::NotAssessedReason),
    NotEligible(super::IneligibleReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IntakeError {
    #[error("resource kind does not match the selected waste check")]
    SubjectKindMismatch,
    #[error("classification does not belong to the selected waste check")]
    ClassificationMismatch,
    #[error("finding log already contains another account or region scope")]
    MixedScope,
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
}

fn account_region_scope(resource: &ResourceKey) -> Result<Vec<u8>, FactError> {
    let account = resource.account.as_str().as_bytes();
    let region = resource.region.as_str().as_bytes();
    let len = b"aws/"
        .len()
        .checked_add(account.len())
        .and_then(|len| len.checked_add(1))
        .and_then(|len| len.checked_add(region.len()))
        .ok_or(FactError::AllocationFailed)?;
    let mut scope = Vec::new();
    scope
        .try_reserve_exact(len)
        .map_err(|_| FactError::AllocationFailed)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(account);
    scope.push(b'/');
    scope.extend_from_slice(region);
    Ok(scope)
}

fn log_scope_matches(log: &FindingLog, expected: &[u8]) -> bool {
    log.entries().iter().all(|entry| {
        matches!(
            entry.selected_context().scope(),
            ResourceScope::Known(scope) if scope.as_bytes() == expected
        )
    })
}

/// Bind one idle-related classification to the shared `FindingLog`.
///
/// Only `Classification::Idle` produces a finding; near misses and
/// insufficient-evidence outcomes are reported without touching the log.
/// Idle findings carry no billable amount and stay `Uncertain { usd_micros: 0 }`.
pub fn record_observation(
    log: &mut FindingLog,
    observation: Observation<'_>,
) -> Result<IntakeOutcome, IntakeError> {
    if observation.resource.kind.as_str() != resource_kind_str(observation.check) {
        return Err(IntakeError::SubjectKindMismatch);
    }
    let finding = match observation.classification {
        Classification::Idle { finding } => finding,
        Classification::NoFinding { check } => {
            if *check != observation.check {
                return Err(IntakeError::ClassificationMismatch);
            }
            return Ok(IntakeOutcome::NoFinding);
        }
        Classification::NotAssessed { check, reason } => {
            if *check != observation.check {
                return Err(IntakeError::ClassificationMismatch);
            }
            return Ok(IntakeOutcome::NotAssessed(*reason));
        }
        Classification::NotEligible { check, reason } => {
            if *check != observation.check {
                return Err(IntakeError::ClassificationMismatch);
            }
            return Ok(IntakeOutcome::NotEligible(*reason));
        }
    };
    if finding.check != observation.check {
        return Err(IntakeError::ClassificationMismatch);
    }
    let scope = account_region_scope(observation.resource)?;
    if !log_scope_matches(log, &scope) {
        return Err(IntakeError::MixedScope);
    }
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)?;
    let outcome = log.record_observation(ObservationInput {
        rule_id: observation.check.as_str().as_bytes(),
        rule_version: IDLE_RULE_VERSION,
        subject_key: observation.resource.id.as_str().as_bytes(),
        evidence_source: evidence_source(observation.check),
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: IDLE_CONFIDENCE_PERMILLE,
        amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
    })?;
    Ok(IntakeOutcome::Published(outcome))
}
