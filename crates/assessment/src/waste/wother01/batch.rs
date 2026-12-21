use super::*;
use crate::evidence::fact::{AmountBasis, Eligibility, FindingLog};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

/// Adapter-provided evidence locator and completed-observation clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleEvidenceBinding<'a> {
    pub source: &'a [u8],
    pub reference: [u8; crate::evidence::fact::STABLE_ID_BYTES],
    pub observed_at_ms: u64,
}

/// Explicit policy result for an idle resource whose billable quantity is unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleUnpricedFinding {
    pub check: CheckId,
    pub resource_id: String,
    pub reason: UnpricedReason,
}

/// Serialized assessment and savings outputs from the production report consumers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleAssessmentReport {
    pub assessment_json: String,
    pub savings_csv: String,
    pub unpriced_findings: Vec<IdleUnpricedFinding>,
}

/// Failure to assess, bind, or publish a bounded idle-resource batch.
#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Debug)]
pub enum IdleAssessmentError {
    #[cfg_attr(not(inventory_verus), error("idle telemetry and evidence binding counts differ"))]
    EvidenceCountMismatch,
    #[cfg_attr(not(inventory_verus), error("idle batch is too large or repeats a check/resource pair"))]
    SubjectLimit,
    #[cfg_attr(not(inventory_verus), error("idle input has invalid typed resource identity"))]
    ResourceIdentity,
    #[cfg_attr(not(inventory_verus), error("idle observation rejected: {0:?}"))]
    Record(RecordError),
    #[cfg_attr(not(inventory_verus), error("idle report view rejected: {0}"))]
    View(crate::evidence::view::ViewError),
    #[cfg_attr(not(inventory_verus), error("assessment JSON encoding rejected: {0}"))]
    Json(crate::report::json::JsonError),
    #[cfg_attr(not(inventory_verus), error("share-safe report construction rejected: {0}"))]
    Redaction(crate::report::redaction::RedactionError),
    #[cfg_attr(not(inventory_verus), error("savings CSV encoding rejected: {0}"))]
    Savings(crate::report::csv::savings::SavingsProjectionError),
    #[cfg_attr(not(inventory_verus), error("idle report allocation failed"))]
    Allocation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BatchSubject {
    check: CheckId,
    account_id: String,
    region_id: String,
    key: ResourceKey,
}

/// Classify and publish both WOther policies through the actual fact and report consumers.
///
/// Telemetry and evidence provenance are supplied by the caller. Adverse and ineligible
/// inputs are recorded as unknown facts; they cannot retain an older idle recommendation.
/// No price is inferred: idle findings carry the explicit no-proven-billable-quantity reason.
pub fn assess_idle_batch(
    caches: &[CacheInput],
    cache_evidence: &[IdleEvidenceBinding<'_>],
    redshifts: &[RedshiftInput],
    redshift_evidence: &[IdleEvidenceBinding<'_>],
) -> Result<IdleAssessmentReport, IdleAssessmentError> {
    if caches.len() != cache_evidence.len() || redshifts.len() != redshift_evidence.len() {
        return Err(IdleAssessmentError::EvidenceCountMismatch);
    }
    let count = caches
        .len()
        .checked_add(redshifts.len())
        .filter(|count| *count <= crate::evidence::fact::MAX_LOG_ENTRIES)
        .ok_or(IdleAssessmentError::SubjectLimit)?;
    let mut subjects = Vec::new();
    subjects
        .try_reserve_exact(count)
        .map_err(|_| IdleAssessmentError::Allocation)?;
    for input in caches {
        push_subject(
            &mut subjects,
            CheckId::IdleElastiCacheCluster,
            &input.account_id,
            &input.region_id,
            &input.cluster_id,
        )?;
    }
    for input in redshifts {
        push_subject(
            &mut subjects,
            CheckId::IdleRedshiftCluster,
            &input.account_id,
            &input.region_id,
            &input.cluster_id,
        )?;
    }

    let mut log = FindingLog::new();
    for (input, evidence) in caches.iter().zip(cache_evidence) {
        let classification = classify_cache_bound(input);
        record_batch_outcome(
            &classification,
            evidence,
            CheckId::IdleElastiCacheCluster,
            &mut log,
        )?;
    }
    for (input, evidence) in redshifts.iter().zip(redshift_evidence) {
        let classification = classify_redshift_bound(input);
        record_batch_outcome(
            &classification,
            evidence,
            CheckId::IdleRedshiftCluster,
            &mut log,
        )?;
    }
    publish_batch(&log, &subjects)
}

fn push_subject(
    subjects: &mut Vec<BatchSubject>,
    check: CheckId,
    account: &str,
    region: &str,
    resource: &str,
) -> Result<(), IdleAssessmentError> {
    if subjects.iter().any(|subject| {
        subject.check == check
            && subject.account_id == account
            && subject.region_id == region
            && subject.key.id.as_str() == resource
    }) {
        return Err(IdleAssessmentError::SubjectLimit);
    }
    subjects.push(BatchSubject {
        check,
        account_id: account.to_owned(),
        region_id: region.to_owned(),
        key: ResourceKey {
            account: AccountId::parse(account).map_err(|_| IdleAssessmentError::ResourceIdentity)?,
            region: Region::parse(region).map_err(|_| IdleAssessmentError::ResourceIdentity)?,
            kind: Kind::parse(check.kind_str()).map_err(|_| IdleAssessmentError::ResourceIdentity)?,
            id: ResourceId::parse(resource).map_err(|_| IdleAssessmentError::ResourceIdentity)?,
        },
    });
    Ok(())
}

fn record_batch_outcome(
    classification: &BoundClassification,
    evidence: &IdleEvidenceBinding<'_>,
    check: CheckId,
    log: &mut FindingLog,
) -> Result<(), IdleAssessmentError> {
    let period = classification
        .period()
        .ok_or(IdleAssessmentError::Record(RecordError::InvalidWindow))?;
    let observation = IdleObservation {
        check,
        cluster_id: classification.resource_id(),
        account_id: classification.account_id(),
        region_id: classification.region_id(),
        evidence_source: evidence.source,
        evidence_reference: evidence.reference,
        period,
        observed_at_ms: evidence.observed_at_ms,
    };
    match record_idle_observation(classification, observation, log) {
        Ok(_) | Err(RecordError::NotIdle) => Ok(()),
        Err(error) => Err(IdleAssessmentError::Record(error)),
    }
}

fn publish_batch(
    log: &FindingLog,
    subjects: &[BatchSubject],
) -> Result<IdleAssessmentReport, IdleAssessmentError> {
    let entries = log.entries();
    let mut coverage = Vec::new();
    coverage
        .try_reserve_exact(entries.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut source_links = Vec::new();
    source_links
        .try_reserve_exact(entries.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut bindings = Vec::new();
    bindings
        .try_reserve_exact(entries.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    let mut unpriced_findings = Vec::new();
    unpriced_findings
        .try_reserve_exact(entries.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;

    for finding in entries {
        let check = check_for_rule(finding.rule_id()).ok_or(IdleAssessmentError::ResourceIdentity)?;
        let subject = std::str::from_utf8(finding.subject_key())
            .map_err(|_| IdleAssessmentError::ResourceIdentity)?;
        let resource = subjects
            .iter()
            .find(|candidate| {
                candidate.check == check
                    && candidate.account_id == resource.key.account.as_str()
                    && candidate.region_id == resource.key.region.as_str()
                    && candidate.key.id.as_str() == subject
            })
            .ok_or(IdleAssessmentError::ResourceIdentity)?;
        let source = finding.evidence_source();
        let eligibility = finding.selected_context().eligibility();
        coverage.push(ResourceCoverageEvidence::new(
            &resource.key,
            eligibility,
            true,
            source,
        ));
        source_links.push((&resource.key, source));
        bindings.push(FindingResourceBinding::new(finding, &resource.key));
        if finding.envelope().amount_basis() == AmountBasis::KnownZero {
            unpriced_findings.push(IdleUnpricedFinding {
                check,
                resource_id: subject.to_owned(),
                reason: UnpricedReason::NoProvenBillableQuantity,
            });
        }
    }
    let eligible = u32::try_from(
        entries
            .iter()
            .filter(|finding| finding.selected_context().eligibility() == Eligibility::Eligible)
            .count(),
    )
    .map_err(|_| IdleAssessmentError::SubjectLimit)?;
    let observed = u32::try_from(entries.len()).map_err(|_| IdleAssessmentError::SubjectLimit)?;
    let observed_at_ms = entries
        .iter()
        .map(|finding| finding.envelope().observed_at_ms())
        .max()
        .unwrap_or(0);
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "other-waste",
                status: SectionStatus::Partial,
                findings: entries,
                eligible_resources: ResourceDenominator::Known { eligible, observed },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Unknown,
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms,
            },
            &bindings,
        )
        .map_err(IdleAssessmentError::View)?;
    let view = builder.finish();
    let assessment_json = crate::report::json::encode(&view).map_err(IdleAssessmentError::Json)?;
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let safe = crate::report::redaction::share_view(
        &view,
        &crate::report::redaction::RedactionPolicy::new(&accounts, &resources, &contacts),
    )
    .map_err(IdleAssessmentError::Redaction)?;
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(unpriced_findings.len())
        .map_err(|_| IdleAssessmentError::Allocation)?;
    for finding in view.findings().filter(|finding| finding.amount_basis() == AmountBasis::KnownZero) {
        recommendations.push(
            idle_savings_recommendation(finding, None)
                .map_err(|_| IdleAssessmentError::ResourceIdentity)?,
        );
    }
    let savings_csv = crate::report::csv::savings::encode_savings_csv(
        &view,
        &safe,
        &recommendations,
    )
    .map_err(IdleAssessmentError::Savings)?;
    Ok(IdleAssessmentReport {
        assessment_json,
        savings_csv,
        unpriced_findings,
    })
}

fn check_for_rule(rule: &[u8]) -> Option<CheckId> {
    if rule == CheckId::IdleElastiCacheCluster.as_str().as_bytes() {
        Some(CheckId::IdleElastiCacheCluster)
    } else if rule == CheckId::IdleRedshiftCluster.as_str().as_bytes() {
        Some(CheckId::IdleRedshiftCluster)
    } else {
        None
    }
}
