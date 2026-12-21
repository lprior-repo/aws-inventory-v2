//! Current report-bound batch consumer for ws307.
//!
//! No S3 Inventory or Analytics evidence adapter and no S3 storage-price
//! resolver is registered in this assessment tree. Therefore a matching live
//! report finding is preserved as an explicit unknown, never converted into a
//! priced recommendation from caller-supplied values.
use crate::evidence::view::AssessmentView;

use super::{
    AssessmentInput, CheckId, CollectedResult, Consumed, DependencyScope, HygieneEvidence,
    ResourceKind, assess, consume,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReportAssessmentError {
    #[error("report assessment allocation failed")]
    Allocation,
}

/// Assess matching findings from the live report and consume exactly one
/// outcome per (deployed resource, check ID). The only accepted IDs are this
/// policy's stable finding IDs. Missing S3 observations, dependency scope,
/// lookback, and authoritative S3 pricing remain explicit not-assessed
/// results; the consumer never infers them from finding presence.
pub fn assess_report(view: &AssessmentView<'_>) -> Result<Vec<Consumed>, ReportAssessmentError> {
    let mut results = Vec::<CollectedResult>::new();
    for finding in view.findings() {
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
            let evidence = HygieneEvidence {
                successful_deliveries: None,
                export_reads: None,
                retained_gib: 0,
                lookback_days: 0,
                retention_lock: false,
            };
            let input = AssessmentInput {
                subject_key,
                kind,
                dependency_scope: None::<DependencyScope>,
                evidence,
            };
            results
                .try_reserve(1)
                .map_err(|_| ReportAssessmentError::Allocation)?;
            results.push(assess(check, input));
        }
    }

    results.sort_unstable_by(|left, right| {
        left.subject_key()
            .cmp(&right.subject_key())
            .then_with(|| left.check().as_str().cmp(right.check().as_str()))
    });

    let mut consumed = Vec::new();
    consumed
        .try_reserve_exact(results.len())
        .map_err(|_| ReportAssessmentError::Allocation)?;
    let mut start = 0;
    while start < results.len() {
        let result = results[start];
        let mut end = start + 1;
        while end < results.len()
            && results[end].subject_key() == result.subject_key()
            && results[end].check() == result.check()
        {
            end += 1;
        }
        consumed.push(consume(
            &results[start..end],
            result.subject_key(),
            result.check(),
        ));
        start = end;
    }
    Ok(consumed)
}
