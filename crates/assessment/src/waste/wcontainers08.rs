use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ReasonCode, StableId,
};
use inventory_core::inventory::{AccountId, Region, ResourceKey};
#[cfg(inventory_verus)]
use vstd::prelude::*;

const RULE_VERSION: &[u8] = b"1";
const SOURCE: &[u8] = b"cloudformation:DescribeStacks/ListStackResources";

#[path = "wcontainers08/decision.rs"]
mod decision;
use decision::{PreviewFindingInputs, preview_stack_finding};
#[path = "wcontainers08/flux_core.rs"]
mod flux_core;
pub const MAX_OBSERVATIONS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiredPreviewEnvironment,
}

impl CheckId {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        "containers.expired_preview_environment"
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDefinition {
    pub id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub signal: &'static str,
    pub minimum_expired_ms: i64,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

impl PolicyDefinition {
    pub const EXPIRED_PREVIEW_ENVIRONMENT: Self = Self {
        id: CheckId::ExpiredPreviewEnvironment,
        eligible_kind: "AWS::CloudFormation::Stack",
        aws_source: "cloudformation:DescribeStacks/ListStackResources",
        units: "UTC epoch milliseconds; stack ownership and reference state",
        signal: "deployed, complete preview stack expiry is at least one full day in the past with complete owner and reference closure",
        minimum_expired_ms: 86_400_000,
        lookback: "expiry timestamp compared with observation time; no rolling lookback",
        exclusions: "retention, legal hold, incomplete owner or reference closure",
        remediation: "notify stack owner for review; do not cascade-delete resources",
    };
}

#[must_use]
pub const fn policy_for(check: CheckId) -> PolicyDefinition {
    match check {
        CheckId::ExpiredPreviewEnvironment => PolicyDefinition::EXPIRED_PREVIEW_ENVIRONMENT,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackEvidence {
    pub deployed: Option<bool>,
    pub preview_environment: Option<bool>,
    pub stack_complete: Option<bool>,
    pub expires_at_ms: Option<i64>,
    pub now_ms: i64,
    pub ownership_inventory_complete: Option<bool>,
    pub owner_tag: Option<String>,
    pub reference_closure_complete: Option<bool>,
    pub retain: Option<bool>,
    pub legal_hold: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingDeploymentState,
    MissingPreviewMarker,
    MissingStackCompletion,
    MissingExpiry,
    InvalidTimestamp,
    MissingOwnershipInventory,
    MissingOwnerTag,
    MissingReferenceClosure,
    MissingProtectionState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    StackNotDeployed,
    NotPreviewEnvironment,
    ExpiryThresholdNotReached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    Retention,
    LegalHold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Finding,
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
    Excluded(ExclusionReason),
}

#[must_use]
pub fn classify(evidence: &StackEvidence) -> Classification {
    let Some(deployed) = evidence.deployed else {
        return Classification::NotAssessed(NotAssessedReason::MissingDeploymentState);
    };
    if !deployed {
        return Classification::NoFinding(NoFindingReason::StackNotDeployed);
    }
    let Some(preview_environment) = evidence.preview_environment else {
        return Classification::NotAssessed(NotAssessedReason::MissingPreviewMarker);
    };
    if !preview_environment {
        return Classification::NoFinding(NoFindingReason::NotPreviewEnvironment);
    }
    let Some(stack_complete) = evidence.stack_complete else {
        return Classification::NotAssessed(NotAssessedReason::MissingStackCompletion);
    };
    if !stack_complete {
        return Classification::NotAssessed(NotAssessedReason::MissingStackCompletion);
    }
    let Some(expires_at_ms) = evidence.expires_at_ms else {
        return Classification::NotAssessed(NotAssessedReason::MissingExpiry);
    };
    if !flux_core::valid_timestamps(evidence.now_ms, expires_at_ms) {
        return Classification::NotAssessed(NotAssessedReason::InvalidTimestamp);
    }
    if !flux_core::closed_inventory(
        evidence.ownership_inventory_complete == Some(true),
        evidence.reference_closure_complete == Some(true),
    ) {
        return if evidence.ownership_inventory_complete != Some(true) {
            Classification::NotAssessed(NotAssessedReason::MissingOwnershipInventory)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
        };
    }
    if evidence
        .owner_tag
        .as_deref()
        .is_none_or(|owner| owner.trim().is_empty())
    {
        return Classification::NotAssessed(NotAssessedReason::MissingOwnerTag);
    }
    let (Some(retain), Some(legal_hold)) = (evidence.retain, evidence.legal_hold) else {
        return Classification::NotAssessed(NotAssessedReason::MissingProtectionState);
    };
    if retain {
        return Classification::Excluded(ExclusionReason::Retention);
    }
    if legal_hold {
        return Classification::Excluded(ExclusionReason::LegalHold);
    }
    if preview_stack_finding(PreviewFindingInputs {
        deployed,
        preview: preview_environment,
        complete: stack_complete,
        ownership: evidence.ownership_inventory_complete == Some(true),
        owner_present: evidence
            .owner_tag
            .as_deref()
            .is_some_and(|owner| !owner.trim().is_empty()),
        references: evidence.reference_closure_complete == Some(true),
        expires_at_ms,
        now_ms: evidence.now_ms,
        retain,
        legal_hold,
    }) {
        Classification::Finding
    } else {
        Classification::NoFinding(NoFindingReason::ExpiryThresholdNotReached)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackObservation {
    pub resource: ResourceKey,
    pub evidence: StackEvidence,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentItem {
    pub resource: ResourceKey,
    pub evidence: StackEvidence,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    pub classification: Classification,
    pub finding_id: Option<StableId>,
}

#[derive(Debug, thiserror::Error)]
pub enum AssessmentError {
    #[error("assessment requires at least one stack observation")]
    EmptyObservations,
    #[error("assessment batch exceeds its observation limit")]
    TooManyObservations,
    #[error("batch contains observations from mixed account or region scopes")]
    MixedScope,
    #[error("stack resource has an invalid kind or empty identifier")]
    InvalidResource,
    #[error("observation period, time, or evidence reference is invalid")]
    InvalidObservation,
    #[error("conflicting observations for one stack")]
    ConflictingObservation,
    #[error("assessment allocation failed")]
    Allocation,
    #[error(transparent)]
    Fact(#[from] FactError),
}

record! {
    #[derive(Debug)]
    pub struct Assessment {
        items: Vec<AssessmentItem> => borrow &[AssessmentItem],
        findings: FindingLog => borrow &FindingLog,
        account: AccountId => borrow &AccountId,
        region: Region => borrow &Region,
    }
}

fn validate_observation(
    observation: &StackObservation,
    account: &AccountId,
    region: &Region,
) -> Result<(), AssessmentError> {
    if observation.resource.account != *account || observation.resource.region != *region {
        return Err(AssessmentError::MixedScope);
    }
    if observation.resource.kind.as_str() != "AWS::CloudFormation::Stack"
        || observation.resource.id.as_str().is_empty()
    {
        return Err(AssessmentError::InvalidResource);
    }
    if observation.period == 0
        || observation.observed_at_ms == 0
        || i64::try_from(observation.observed_at_ms).is_err()
        || observation
            .evidence_reference
            .as_bytes()
            .iter()
            .all(|byte| *byte == 0)
        || u64::try_from(observation.evidence.now_ms).ok() != Some(observation.observed_at_ms)
    {
        return Err(AssessmentError::InvalidObservation);
    }
    Ok(())
}

fn conflicting_observation(existing: &AssessmentItem, observation: &StackObservation) -> bool {
    existing.evidence != observation.evidence
        || existing.evidence_reference != observation.evidence_reference
        || existing.period != observation.period
        || existing.observed_at_ms != observation.observed_at_ms
}

fn build_stack_finding(
    observation: &StackObservation,
    account: &AccountId,
    region: &Region,
    classification: Classification,
    findings: &mut FindingLog,
) -> Result<Option<StableId>, AssessmentError> {
    if classification != Classification::Finding {
        return Ok(None);
    }
    let mut scope = Vec::new();
    let scope_len = account
        .as_str()
        .len()
        .checked_add(region.as_str().len())
        .and_then(|len| len.checked_add(1))
        .ok_or(AssessmentError::Allocation)?;
    scope
        .try_reserve_exact(scope_len)
        .map_err(|_| AssessmentError::Allocation)?;
    scope.extend_from_slice(account.as_str().as_bytes());
    scope.push(b'/');
    scope.extend_from_slice(region.as_str().as_bytes());
    let context = EvidenceContext::known(Eligibility::Eligible, &scope)?;
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
    })?;
    let finding = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: CheckId::ExpiredPreviewEnvironment.as_str().as_bytes(),
        rule_version: RULE_VERSION,
        subject_key: observation.resource.id.as_str().as_bytes(),
        evidence_source: SOURCE,
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        envelope,
    })?;
    findings.record(&finding)?;
    Ok(Some(finding.stable_id()))
}

pub fn assess(observations: &[StackObservation]) -> Result<Assessment, AssessmentError> {
    if observations.is_empty() {
        return Err(AssessmentError::EmptyObservations);
    }
    if observations.len() > MAX_OBSERVATIONS {
        return Err(AssessmentError::TooManyObservations);
    }
    let first = observations
        .first()
        .ok_or(AssessmentError::TooManyObservations)?;
    let account = first.resource.account.clone();
    let region = first.resource.region.clone();
    let mut items: Vec<AssessmentItem> =
        crate::try_vec_exact(observations.len(), AssessmentError::Allocation)?;
    let mut findings = FindingLog::new();
    for observation in observations {
        validate_observation(observation, &account, &region)?;
        if let Some(existing) = items
            .iter()
            .find(|item: &&AssessmentItem| item.resource == observation.resource)
        {
            if conflicting_observation(existing, observation) {
                return Err(AssessmentError::ConflictingObservation);
            }
            continue;
        }
        let classification = classify(&observation.evidence);
        let finding_id = build_stack_finding(
            observation,
            &account,
            &region,
            classification,
            &mut findings,
        )?;
        items.push(AssessmentItem {
            resource: observation.resource.clone(),
            evidence: observation.evidence.clone(),
            evidence_reference: observation.evidence_reference,
            period: observation.period,
            observed_at_ms: observation.observed_at_ms,
            classification,
            finding_id,
        });
    }
    Ok(Assessment {
        items,
        findings,
        account,
        region,
    })
}

#[path = "wcontainers08/consumer.rs"]
pub mod consumer;

#[path = "../../../../specs/verus/proofAiwcontainers08.rs"]
#[cfg(inventory_verus)]
mod verus_proof;

#[cfg(test)]
mod tests {
    use super::*;

    fn qualifying() -> StackEvidence {
        StackEvidence {
            deployed: Some(true),
            preview_environment: Some(true),
            stack_complete: Some(true),
            expires_at_ms: Some(1_000),
            now_ms: 86_401_000,
            ownership_inventory_complete: Some(true),
            owner_tag: Some("team".to_owned()),
            reference_closure_complete: Some(true),
            retain: Some(false),
            legal_hold: Some(false),
        }
    }

    #[test]
    fn expiry_boundary_and_one_millisecond_near_miss() {
        let mut evidence = qualifying();
        assert_eq!(classify(&evidence), Classification::Finding);
        evidence.expires_at_ms = Some(evidence.now_ms - 86_400_000 + 1);
        assert_eq!(
            classify(&evidence),
            Classification::NoFinding(NoFindingReason::ExpiryThresholdNotReached)
        );
        evidence.expires_at_ms = Some(evidence.now_ms - 86_400_000);
        assert_eq!(classify(&evidence), Classification::Finding);
        evidence.expires_at_ms = Some(evidence.now_ms - 86_400_000 - 1);
        assert_eq!(classify(&evidence), Classification::Finding);
    }

    #[test]
    fn missing_evidence_and_protection_are_not_cleanup_guidance() {
        let mut evidence = qualifying();
        evidence.preview_environment = None;
        assert_eq!(
            classify(&evidence),
            Classification::NotAssessed(NotAssessedReason::MissingPreviewMarker)
        );
        evidence = qualifying();
        evidence.expires_at_ms = None;
        assert_eq!(
            classify(&evidence),
            Classification::NotAssessed(NotAssessedReason::MissingExpiry)
        );
        evidence = qualifying();
        evidence.stack_complete = None;
        assert_eq!(
            classify(&evidence),
            Classification::NotAssessed(NotAssessedReason::MissingStackCompletion)
        );
        evidence = qualifying();
        evidence.stack_complete = Some(false);
        assert_eq!(
            classify(&evidence),
            Classification::NotAssessed(NotAssessedReason::MissingStackCompletion)
        );
        evidence = qualifying();
        evidence.ownership_inventory_complete = Some(false);
        assert_eq!(
            classify(&evidence),
            Classification::NotAssessed(NotAssessedReason::MissingOwnershipInventory)
        );
        evidence = qualifying();
        evidence.reference_closure_complete = Some(false);
        assert_eq!(
            classify(&evidence),
            Classification::NotAssessed(NotAssessedReason::MissingReferenceClosure)
        );
        evidence = qualifying();
        evidence.owner_tag = None;
        assert_eq!(
            classify(&evidence),
            Classification::NotAssessed(NotAssessedReason::MissingOwnerTag)
        );
        evidence = qualifying();
        evidence.legal_hold = Some(true);
        assert_eq!(
            classify(&evidence),
            Classification::Excluded(ExclusionReason::LegalHold)
        );
    }
}
