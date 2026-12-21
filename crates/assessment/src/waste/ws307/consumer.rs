//! Report-bound batch consumer for ws307; retains the typed evidence behind
//! every conservative unknown assessment so distinct findings remain visible.
//!
//! No S3 Inventory or Analytics evidence adapter and no S3 storage-price
//! resolver is registered in this assessment tree. Matching live report
//! findings therefore remain explicit unknowns.
use crate::evidence::{fact::Finding, view::AssessmentView};
use inventory_core::inventory::ResourceKey;

use super::{
    AssessmentInput, CheckId, CollectedResult, Consumed, HygieneEvidence, ResourceKind, assess,
    consume,
};

#[derive(Clone, Debug, PartialEq)]
pub struct ReportAssessment {
    pub resource: ResourceKey,
    pub period: u64,
    /// Original typed evidence for every finding grouped into this outcome.
    pub findings: Vec<Finding>,
    pub outcome: Consumed,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReportAssessmentError {
    #[error("report assessment allocation failed")]
    Allocation,
}

/// Assess matching findings from the live report and preserve one outcome per
/// (deployed resource, check ID, period). No S3 evidence collector or
/// authoritative storage-price resolver is registered in this assessment
/// tree, so matching findings remain explicit unknowns.
pub fn assess_report(
    view: &AssessmentView<'_>,
) -> Result<Vec<ReportAssessment>, ReportAssessmentError> {
    let mut results = Vec::<(usize, &ResourceKey, u64, CollectedResult, Finding)>::new();
    for (ordinal, finding) in view.findings().enumerate() {
        for check in [CheckId::InventoryDestination, CheckId::AnalyticsExport] {
            if finding.finding().rule_id() != check.as_str().as_bytes() {
                continue;
            }
            let digest = finding.resource().digest();
            let mut subject_key = [0; 16];
            subject_key.copy_from_slice(&digest.as_bytes()[..16]);
            if finding.resource().kind.as_str() != "AWS::S3::Bucket" {
                continue;
            }
            let kind = ResourceKind::S3Bucket;
            let input = AssessmentInput {
                subject_key,
                kind,
                dependency_scope: None,
                evidence: HygieneEvidence {
                    successful_deliveries: None,
                    export_reads: None,
                    retained_gib: 0,
                    lookback_days: 0,
                    retention_lock: false,
                },
            };
            results
                .try_reserve(1)
                .map_err(|_| ReportAssessmentError::Allocation)?;
            results.push((
                ordinal,
                finding.resource(),
                finding.finding().period(),
                assess(check, input),
                *finding.finding(),
            ));
        }
    }

    results.sort_unstable_by(|left, right| {
        left.3
            .subject_key()
            .cmp(&right.3.subject_key())
            .then_with(|| left.3.check().as_str().cmp(right.3.check().as_str()))
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.cmp(&right.2))
            .then_with(|| left.4.stable_id().cmp(&right.4.stable_id()))
            .then_with(|| left.4.rule_id().cmp(right.4.rule_id()))
            .then_with(|| left.4.rule_version().cmp(right.4.rule_version()))
            .then_with(|| {
                left.4
                    .evidence_source()
                    .cmp(right.4.evidence_source())
            })
            .then_with(|| {
                left.4
                    .selected_provenance()
                    .evidence_reference()
                    .as_bytes()
                    .cmp(
                        right
                            .4
                            .selected_provenance()
                            .evidence_reference()
                            .as_bytes(),
                    )
            })
            .then_with(|| left.0.cmp(&right.0))
    });

    let mut consumed = Vec::new();
    consumed
        .try_reserve_exact(results.len())
        .map_err(|_| ReportAssessmentError::Allocation)?;
    let mut period_results = Vec::new();
    period_results
        .try_reserve_exact(results.len())
        .map_err(|_| ReportAssessmentError::Allocation)?;
    let mut start = 0;
    while start < results.len() {
        let resource = results[start].1;
        let period = results[start].2;
        let result = results[start].3;
        let mut end = start + 1;
        while end < results.len()
            && results[end].3.subject_key() == result.subject_key()
            && results[end].3.check() == result.check()
            && results[end].1 == resource
            && results[end].2 == period
        {
            end += 1;
        }
        period_results.clear();
        let grouped = &results[start..end];
        let mut distinct_findings = 0;
        for (index, (_, _, _, collected, finding)) in grouped.iter().enumerate() {
            period_results.push(*collected);
            if !grouped[..index]
                .iter()
                .any(|(_, _, _, _, prior)| prior == finding)
            {
                distinct_findings += 1;
            }
        }
        let outcome = if distinct_findings <= 1 {
            consume(&period_results, result.subject_key(), result.check())
        } else {
            Consumed::Conflict {
                count: distinct_findings,
            }
        };
        let mut originals = Vec::new();
        originals
            .try_reserve_exact(end - start)
            .map_err(|_| ReportAssessmentError::Allocation)?;
        originals.extend(results[start..end].iter().map(|(_, _, _, _, finding)| *finding));
        consumed.push(ReportAssessment {
            resource: resource.clone(),
            period,
            findings: originals,
            outcome,
        });
        start = end;
    }
    Ok(consumed)
}
