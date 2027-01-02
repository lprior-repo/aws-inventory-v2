#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SnapshotCompletion {
        Complete,
        Incomplete,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SnapshotOutcome {
        Complete,
        Partial,
        Inaccessible,
        Unsupported,
        Failed,
        Unobserved,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Classification {
        Deleted,
        NeverSeen,
        Present,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct EvidenceScope<'a> {
        pub account: &'a str,
        pub region: &'a str,
        pub service: &'a str,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SnapshotEvidence<'a> {
        pub completion: SnapshotCompletion,
        pub outcome: SnapshotOutcome,
        pub scope: EvidenceScope<'a>,
        pub members: &'a [&'a str],
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct OrphanRow<'a> {
        pub resource_id: &'a str,
        pub scope: EvidenceScope<'a>,
        pub amount_scaled: u64,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RowAssessment {
        pub classification: Classification,
        pub deleted_cost_scaled: Option<u64>,
    }

    pub open spec fn completion_eq(a: SnapshotCompletion, b: SnapshotCompletion) -> bool {
        match (a, b) {
            (SnapshotCompletion::Complete, SnapshotCompletion::Complete) => true,
            (SnapshotCompletion::Incomplete, SnapshotCompletion::Incomplete) => true,
            _ => false,
        }
    }

    pub open spec fn outcome_eq(a: SnapshotOutcome, b: SnapshotOutcome) -> bool {
        match (a, b) {
            (SnapshotOutcome::Complete, SnapshotOutcome::Complete) => true,
            (SnapshotOutcome::Partial, SnapshotOutcome::Partial) => true,
            (SnapshotOutcome::Inaccessible, SnapshotOutcome::Inaccessible) => true,
            (SnapshotOutcome::Unsupported, SnapshotOutcome::Unsupported) => true,
            (SnapshotOutcome::Failed, SnapshotOutcome::Failed) => true,
            (SnapshotOutcome::Unobserved, SnapshotOutcome::Unobserved) => true,
            _ => false,
        }
    }

    pub open spec fn classification_eq(a: Classification, b: Classification) -> bool {
        match (a, b) {
            (Classification::Deleted, Classification::Deleted) => true,
            (Classification::NeverSeen, Classification::NeverSeen) => true,
            (Classification::Present, Classification::Present) => true,
            (Classification::Unknown, Classification::Unknown) => true,
            _ => false,
        }
    }

    pub open spec fn complete_for(scope: EvidenceScope<'_>, ev: SnapshotEvidence<'_>) -> bool {
        completion_eq(ev.completion, SnapshotCompletion::Complete)
            && outcome_eq(ev.outcome, SnapshotOutcome::Complete)
            && scope.account == ev.scope.account
            && scope.region == ev.scope.region
            && scope.service == ev.scope.service
    }

    pub open spec fn contains(haystack: &[&str], needle: &str) -> bool {
        haystack.view().contains(needle)
    }

    pub open spec fn classify(
        row: OrphanRow<'_>,
        historical_ids: &[&str],
        ev: SnapshotEvidence<'_>,
    ) -> Classification {
        if !complete_for(row.scope, ev) {
            Classification::Unknown
        } else if contains(ev.members, row.resource_id) {
            Classification::Present
        } else if contains(historical_ids, row.resource_id) {
            Classification::Deleted
        } else {
            Classification::NeverSeen
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotCompletion {
    Complete,
    Incomplete,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotOutcome {
    Complete,
    Partial,
    Inaccessible,
    Unsupported,
    Failed,
    Unobserved,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Deleted,
    NeverSeen,
    Present,
    Unknown,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceScope<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub service: &'a str,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotEvidence<'a> {
    pub completion: SnapshotCompletion,
    pub outcome: SnapshotOutcome,
    pub scope: EvidenceScope<'a>,
    pub members: &'a [&'a str],
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrphanRow<'a> {
    pub resource_id: &'a str,
    pub scope: EvidenceScope<'a>,
    pub amount_scaled: u64,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowAssessment {
    pub classification: Classification,
    pub deleted_cost_scaled: Option<u64>,
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn complete_for(scope: EvidenceScope<'_>, ev: SnapshotEvidence<'_>) -> bool {
    ev.completion == SnapshotCompletion::Complete
        && ev.outcome == SnapshotOutcome::Complete
        && scope.account == ev.scope.account
        && scope.region == ev.scope.region
        && scope.service == ev.scope.service
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn contains(haystack: &[&str], needle: &str) -> bool {
    haystack.contains(&needle)
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify(
    row: OrphanRow<'_>,
    historical_ids: &[&str],
    ev: SnapshotEvidence<'_>,
) -> Classification {
    if !complete_for(row.scope, ev) {
        return Classification::Unknown;
    }
    if contains(ev.members, row.resource_id) {
        return Classification::Present;
    }
    if contains(historical_ids, row.resource_id) {
        return Classification::Deleted;
    }
    Classification::NeverSeen
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OrphanCostError {
    #[error("allocation failed while indexing orphan-cost evidence")]
    AllocationFailure,
}

struct MemberIndex<'a> {
    members: std::collections::HashSet<&'a str>,
    historical: std::collections::HashSet<&'a str>,
}

impl<'a> MemberIndex<'a> {
    fn build(members: &[&'a str], historical_ids: &[&'a str]) -> Result<Self, OrphanCostError> {
        Ok(Self {
            members: index_ids(members)?,
            historical: index_ids(historical_ids)?,
        })
    }

    fn classify(&self, row: &OrphanRow<'_>, ev: &SnapshotEvidence<'_>) -> Classification {
        if !complete_for(row.scope, *ev) {
            return Classification::Unknown;
        }
        if self.members.contains(row.resource_id) {
            return Classification::Present;
        }
        if self.historical.contains(row.resource_id) {
            return Classification::Deleted;
        }
        Classification::NeverSeen
    }
}

fn index_ids<'a>(ids: &[&'a str]) -> Result<std::collections::HashSet<&'a str>, OrphanCostError> {
    let mut set = std::collections::HashSet::new();
    set.try_reserve(ids.len())
        .map_err(|_| OrphanCostError::AllocationFailure)?;
    set.extend(ids.iter().copied());
    Ok(set)
}

#[cfg_attr(inventory_verus, verifier::external_body)]
pub fn deleted_cost<'a>(
    rows: &[OrphanRow<'_>],
    deleted_scope: EvidenceScope<'_>,
    historical_ids: &[&'a str],
    ev: SnapshotEvidence<'a>,
) -> Result<Option<u64>, OrphanCostError> {
    if !complete_for(deleted_scope, ev) {
        return Ok(None);
    }
    let index = MemberIndex::build(ev.members, historical_ids)?;
    Ok(rows
        .iter()
        .copied()
        .filter(|row| index.classify(row, &ev) == Classification::Deleted)
        .try_fold(0u64, |acc, row| acc.checked_add(row.amount_scaled)))
}

#[cfg_attr(inventory_verus, verifier::external_body)]
pub fn assess<'a>(
    rows: &[OrphanRow<'_>],
    deleted_scope: EvidenceScope<'_>,
    historical_ids: &[&'a str],
    ev: SnapshotEvidence<'a>,
) -> Result<Vec<RowAssessment>, OrphanCostError> {
    let mut out = Vec::new();
    out.try_reserve_exact(rows.len())
        .map_err(|_| OrphanCostError::AllocationFailure)?;
    if !complete_for(deleted_scope, ev) {
        out.resize(
            rows.len(),
            RowAssessment {
                classification: Classification::Unknown,
                deleted_cost_scaled: None,
            },
        );
        return Ok(out);
    }
    let index = MemberIndex::build(ev.members, historical_ids)?;
    let mut cost = Some(0u64);
    for row in rows.iter().copied() {
        let classification = index.classify(&row, &ev);
        if classification == Classification::Deleted {
            cost = cost.and_then(|sum| sum.checked_add(row.amount_scaled));
        }
        out.push(RowAssessment {
            classification,
            deleted_cost_scaled: None,
        });
    }
    for assessment in &mut out {
        if assessment.classification != Classification::Unknown {
            assessment.deleted_cost_scaled = cost;
        }
    }
    Ok(out)
}
