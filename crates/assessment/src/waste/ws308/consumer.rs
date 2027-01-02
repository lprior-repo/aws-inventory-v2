use inventory_core::inventory::ResourceKey;

use super::{
    CheckId, Disposition, EconomicEffect, FindingClass, NoEconomicClaimReason, NotAssessedReason,
    S3_EVIDENCE_SOURCE, S3Evidence, classify,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder, ViewError,
};

pub const MAX_OBSERVATIONS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3Observation<'a> {
    pub resource: &'a ResourceKey,
    pub evidence: S3Evidence,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub evidence_period: u64,
    pub observed_at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct S3ReportRow {
    pub subject_key: Vec<u8>,
    pub check_id: &'static str,
    pub disposition: Disposition,
    pub economic_effect: EconomicEffect,
    pub evidence_reference: EvidenceReference,
    pub age_days: Option<u64>,
}

#[derive(Debug)]
pub struct S3Publication<'a> {
    pub rows: Vec<S3ReportRow>,
    pub view: AssessmentView<'a>,
}

#[derive(Debug, thiserror::Error)]
pub enum PublishError {
    #[error("S3 observation count exceeds {MAX_OBSERVATIONS}")]
    TooManyObservations,
    #[error("conflicting evidence for the same S3 object and check")]
    ConflictingDuplicate,
    #[error("a FindingLog batch must contain one account and region")]
    MixedScope,
    #[error("S3 observation source does not match the early-deletion policy")]
    EvidenceSourceMismatch,
    #[error("S3 publication allocation failed")]
    Allocation,
    #[error("S3 finding was not retained in the log")]
    UnboundFinding,
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error(transparent)]
    View(#[from] ViewError),
}

fn bounded_vec<T>(capacity: usize) -> Result<Vec<T>, PublishError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(capacity)
        .map_err(|_| PublishError::Allocation)?;
    Ok(values)
}
fn copy_subject_key(resource: &ResourceKey) -> Result<Vec<u8>, PublishError> {
    let subject = resource.id.as_str().as_bytes();
    let mut key = bounded_vec(subject.len())?;
    key.extend_from_slice(subject);
    Ok(key)
}

fn same_observation(left: &S3Observation<'_>, right: &S3Observation<'_>) -> bool {
    left.resource == right.resource
        && left.evidence == right.evidence
        && left.evidence_source == right.evidence_source
        && left.evidence_reference == right.evidence_reference
        && left.evidence_period == right.evidence_period
        && left.observed_at_ms == right.observed_at_ms
}

fn no_claim() -> EconomicEffect {
    EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
}

fn finding_for(observation: &S3Observation<'_>) -> Result<Finding, PublishError> {
    if observation.evidence_source != S3_EVIDENCE_SOURCE.as_bytes() {
        return Err(PublishError::EvidenceSourceMismatch);
    }
    let account = observation.resource.account.as_str().as_bytes();
    let region = observation.resource.region.as_str().as_bytes();
    let capacity = 5_usize
        .checked_add(account.len())
        .and_then(|capacity| capacity.checked_add(region.len()))
        .ok_or(PublishError::Allocation)?;
    let mut scope = Vec::new();
    scope
        .try_reserve_exact(capacity)
        .map_err(|_| PublishError::Allocation)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(account);
    scope.push(b'/');
    scope.extend_from_slice(region);
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
    })?;
    Ok(Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: CheckId::EarlyDeletionFees.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: observation.resource.id.as_str().as_bytes(),
        evidence_source: observation.evidence_source,
        evidence_reference: observation.evidence_reference,
        period: observation.evidence_period,
        envelope,
    })?)
}

fn distinct_observations<'a, 'slice>(
    observations: &'slice [S3Observation<'a>],
) -> Result<Vec<&'slice S3Observation<'a>>, PublishError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(PublishError::TooManyObservations);
    }
    if let Some(first) = observations.first()
        && observations.iter().any(|observation| {
            observation.resource.account != first.resource.account
                || observation.resource.region != first.resource.region
        })
    {
        return Err(PublishError::MixedScope);
    }
    let mut seen: Vec<&'slice S3Observation<'a>> = bounded_vec(observations.len())?;
    for observation in observations {
        if let Some(previous) = seen
            .iter()
            .find(|previous| previous.resource == observation.resource)
        {
            if same_observation(previous, observation) {
                continue;
            }
            return Err(PublishError::ConflictingDuplicate);
        }
        seen.push(observation);
    }
    Ok(seen)
}

struct ObservationRows<'a> {
    rows: Vec<S3ReportRow>,
    finding_resources: Vec<&'a ResourceKey>,
    coverage: Vec<ResourceCoverageEvidence<'a>>,
    source_links: Vec<(&'a ResourceKey, &'a [u8])>,
}

fn observation_rows<'resource>(
    log: &mut FindingLog,
    seen: Vec<&S3Observation<'resource>>,
) -> Result<ObservationRows<'resource>, PublishError> {
    let mut rows = bounded_vec(seen.len())?;
    let mut finding_resources = bounded_vec(seen.len())?;
    let mut coverage = bounded_vec(seen.len())?;
    let mut source_links = bounded_vec(seen.len())?;
    for observation in seen {
        let mut result = classify(observation.evidence);
        if observation.resource.kind.as_str() != "AWS::S3::Object" {
            result.disposition = Disposition::NotAssessed(NotAssessedReason::InvalidSubjectKind);
            result.economic_effect = no_claim();
            result.evidence.age_days = None;
        } else if observation.evidence_source != S3_EVIDENCE_SOURCE.as_bytes() {
            result.disposition =
                Disposition::NotAssessed(NotAssessedReason::EvidenceSourceMismatch);
            result.economic_effect = no_claim();
            result.evidence.age_days = None;
        }
        let row = S3ReportRow {
            subject_key: copy_subject_key(observation.resource)?,
            check_id: result.id.as_str(),
            disposition: result.disposition,
            economic_effect: result.economic_effect,
            evidence_reference: observation.evidence_reference,
            age_days: result.evidence.age_days,
        };
        let valid_subject = observation.resource.kind.as_str() == "AWS::S3::Object"
            && observation.evidence_source == S3_EVIDENCE_SOURCE.as_bytes();
        if valid_subject {
            source_links.push((observation.resource, observation.evidence_source));
            if !coverage
                .iter()
                .any(|item: &ResourceCoverageEvidence<'_>| item.resource() == observation.resource)
            {
                coverage.push(ResourceCoverageEvidence::new(
                    observation.resource,
                    Eligibility::Eligible,
                    true,
                    observation.evidence_source,
                ));
            }
        }
        if matches!(
            result.disposition,
            Disposition::Finding {
                class: FindingClass::Waste,
                ..
            }
        ) {
            let finding = finding_for(observation)?;
            log.record(&finding)?;
            if !finding_resources.contains(&observation.resource) {
                finding_resources.push(observation.resource);
            }
        }
        rows.push(row);
    }
    Ok(ObservationRows {
        rows,
        finding_resources,
        coverage,
        source_links,
    })
}

fn retained_bindings<'log, 'resource>(
    log: &'log FindingLog,
    finding_resources: Vec<&'resource ResourceKey>,
) -> Result<(Vec<&'log Finding>, Vec<FindingResourceBinding<'log>>), PublishError>
where
    'resource: 'log,
{
    let mut findings = bounded_vec(finding_resources.len())?;
    let mut bindings = bounded_vec(finding_resources.len())?;
    for resource in finding_resources {
        let retained = log
            .entries()
            .iter()
            .find(|candidate| {
                candidate.rule_id() == CheckId::EarlyDeletionFees.as_str().as_bytes()
                    && candidate.subject_key() == resource.id.as_str().as_bytes()
            })
            .ok_or(PublishError::UnboundFinding)?;
        findings.push(retained);
        bindings.push(FindingResourceBinding::new(retained, resource));
    }
    Ok((findings, bindings))
}

fn publication_view<'a>(
    findings: &[&'a Finding],
    bindings: &[FindingResourceBinding<'a>],
    coverage: &[ResourceCoverageEvidence<'a>],
    source_links: &[(&'a ResourceKey, &'a [u8])],
    observations: &[S3Observation<'a>],
) -> Result<AssessmentView<'a>, PublishError> {
    let mut builder = ViewBuilder::new();
    if !findings.is_empty() {
        let eligible = u32::try_from(coverage.len()).map_err(|_| PublishError::Allocation)?;
        builder.add_section_with_finding_resources(
            SectionInput {
                id: CheckId::EarlyDeletionFees.as_str(),
                status: SectionStatus::Partial,
                findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible,
                    observed: eligible,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links,
                scope_explanations: &[],
                observed_at_ms: observations
                    .iter()
                    .filter(|item| {
                        item.resource.kind.as_str() == "AWS::S3::Object"
                            && item.evidence_source == S3_EVIDENCE_SOURCE.as_bytes()
                    })
                    .map(|item| item.observed_at_ms)
                    .max()
                    .unwrap_or(0),
            },
            bindings,
        )?;
    }
    Ok(builder.finish())
}

pub fn publish<'log, 'resource>(
    log: &'log mut FindingLog,
    observations: &[S3Observation<'resource>],
) -> Result<S3Publication<'log>, PublishError>
where
    'resource: 'log,
{
    let seen = distinct_observations(observations)?;
    let ObservationRows {
        rows,
        finding_resources,
        coverage,
        source_links,
    } = observation_rows(log, seen)?;
    let (findings, bindings) = retained_bindings(log, finding_resources)?;
    let view = publication_view(&findings, &bindings, &coverage, &source_links, observations)?;
    Ok(S3Publication { rows, view })
}
