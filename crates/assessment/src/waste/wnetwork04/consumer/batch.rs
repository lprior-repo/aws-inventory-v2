#![cfg(not(inventory_verus))]

use super::{
    Assessment, BatchError, CheckId, MAX_BATCH_EVIDENCE, NetworkEvidence, Subject, assess,
};
use std::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct SubjectKey<'a> {
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    resource_id: &'a str,
}

fn subject_key<'a>(subject: &Subject<'a>) -> SubjectKey<'a> {
    SubjectKey {
        account: subject.account,
        region: subject.region,
        kind: subject.kind.aws_kind(),
        resource_id: subject.resource_id,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum EvidenceKey<'a> {
    FirewallEndpoint(Option<SubjectKey<'a>>),
    Accelerator(Option<SubjectKey<'a>>),
}

fn evidence_key<'data>(evidence: &NetworkEvidence<'data>) -> EvidenceKey<'data> {
    let subject = evidence.subject.as_ref().map(subject_key);
    match evidence.check_id {
        CheckId::FirewallEndpoint => EvidenceKey::FirewallEndpoint(subject),
        CheckId::Accelerator => EvidenceKey::Accelerator(subject),
    }
}

pub fn evaluate<'a>(rows: &[NetworkEvidence<'a>]) -> Result<Vec<Assessment<'a>>, BatchError<'a>> {
    if rows.len() > MAX_BATCH_EVIDENCE {
        return Err(BatchError::TooManyEvidence);
    }
    let mut assessed: Vec<Assessment<'a>> = Vec::new();
    assessed
        .try_reserve_exact(rows.len())
        .map_err(|_| BatchError::AllocationFailed)?;
    let mut index =
        crate::waste::live_consumer::FirstSeen::try_new(rows.len(), BatchError::AllocationFailed)?;
    for evidence in rows {
        if let Some(existing_index) = index.prior(evidence_key(evidence), assessed.len())
            && let Some(existing) = assessed.get(existing_index)
        {
            if assessments_match(existing, evidence) {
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
            assessment.subject.as_ref().map(subject_key),
            assessment.interval,
        )
    });
    Ok(assessed)
}
fn assessments_match(existing: &Assessment<'_>, evidence: &NetworkEvidence<'_>) -> bool {
    existing.signal == super::evaluated_signal(evidence)
        && existing.subject.map(|subject| subject.related)
            == evidence.subject.map(|subject| subject.related)
        && existing.observation == evidence.observation
        && existing.interval == evidence.interval
        && existing.protection == evidence.protection
        && existing.price == evidence.price
}
