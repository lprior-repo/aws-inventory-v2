#![cfg(not(inventory_verus))]

use super::{
    Assessment, BatchError, CheckId, MAX_BATCH_EVIDENCE, NetworkEvidence, Subject, assess,
};
use std::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct SubjectKey<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    resource_id: &'a str,
}

fn subject_key(subject: Subject<'_>) -> SubjectKey<'_> {
    SubjectKey {
        account: subject.account,
        region: subject.region,
        kind: subject.kind.aws_kind(),
        resource_id: subject.resource_id,
    }
}

fn evidence_key(evidence: &NetworkEvidence<'_>) -> (CheckId, Option<SubjectKey<'_>>) {
    (evidence.check_id, evidence.subject.map(subject_key))
}

/// Consume a bounded batch.  Exact bound records deduplicate; distinct evidence
/// for the same check and subject is rejected rather than double-counted.
pub fn evaluate<'a>(rows: &[NetworkEvidence<'a>]) -> Result<Vec<Assessment<'a>>, BatchError<'a>> {
    if rows.len() > MAX_BATCH_EVIDENCE {
        return Err(BatchError::TooManyEvidence);
    }
    let mut assessed = Vec::new();
    assessed
        .try_reserve_exact(rows.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    for evidence in rows {
        let key = evidence_key(evidence);
        if let Some(existing) = assessed.iter().find(|existing: &&Assessment<'a>| {
            (existing.check_id, existing.subject.map(subject_key)) == key
        }) {
            if existing.signal == evidence.signal
                && existing.subject.map(|subject| subject.related)
                    == evidence.subject.map(|subject| subject.related)
                && existing.observation == evidence.observation
                && existing.interval == evidence.interval
                && existing.protection == evidence.protection
                && existing.price == evidence.price
            {
                continue;
            }
            return Err(BatchError::ConflictingEvidence {
                check_id: evidence.check_id,
                subject: evidence.subject,
            });
        }
        assessed.push(assess(evidence));
    }
    assessed.sort_by_key(|assessment| {
        (
            assessment.check_id.stable_id(),
            assessment.subject.map(subject_key),
            assessment.interval,
        )
    });
    Ok(assessed)
}
