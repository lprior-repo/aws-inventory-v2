#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. Types live inside `verus!` so Verus derives
// PartialEq/Eq structurally and reduces concrete equality on witnesses.
// =====================================================================
#[cfg(inventory_verus)]
verus! {
    /// Snapshot collection completeness, mirrors `AssessmentAib06.SweepCompletions`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SnapshotCompletion {
        Complete,
        Incomplete,
    }

    /// Snapshot outcome class, mirrors `AssessmentAib06.ScopeOutcomes`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum SnapshotOutcome {
        Complete,
        Partial,
        Inaccessible,
        Unsupported,
        Failed,
        Unobserved,
    }

    /// Per-resource classification, mirrors `AssessmentAib06.Classifications`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Classification {
        Deleted,
        NeverSeen,
        Present,
        Unknown,
    }

    /// Scope tuple a CUR row is matched against, mirrors `AssessmentAib06.ScopeMatches`.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct EvidenceScope<'a> {
        pub account: &'a str,
        pub region: &'a str,
        pub service: &'a str,
    }

    /// A snapshot observation for one account/region/service scope.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SnapshotEvidence<'a> {
        pub completion: SnapshotCompletion,
        pub outcome: SnapshotOutcome,
        pub scope: EvidenceScope<'a>,
        pub members: &'a [&'a str],
    }

    /// One unresolved CUR row carrying the fields the classifier needs.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct OrphanRow<'a> {
        pub resource_id: &'a str,
        pub scope: EvidenceScope<'a>,
        pub amount_scaled: u64,
    }

    /// Outcome of classifying one row against one snapshot.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RowAssessment {
        pub classification: Classification,
        pub deleted_cost_scaled: Option<u64>,
    }

    /// Structural equality on `SnapshotCompletion` (derived `eq` is external to
    /// Verus, so compare via an explicit spec match).
    pub open spec fn completion_eq(a: SnapshotCompletion, b: SnapshotCompletion) -> bool {
        match (a, b) {
            (SnapshotCompletion::Complete, SnapshotCompletion::Complete) => true,
            (SnapshotCompletion::Incomplete, SnapshotCompletion::Incomplete) => true,
            _ => false,
        }
    }

    /// Structural equality on `SnapshotOutcome`.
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

    /// Structural equality on `Classification`.
    pub open spec fn classification_eq(a: Classification, b: Classification) -> bool {
        match (a, b) {
            (Classification::Deleted, Classification::Deleted) => true,
            (Classification::NeverSeen, Classification::NeverSeen) => true,
            (Classification::Present, Classification::Present) => true,
            (Classification::Unknown, Classification::Unknown) => true,
            _ => false,
        }
    }

    /// True when the snapshot is a complete, fully-observed read whose scope matches
    /// the row's scope. Mirrors `AssessmentAib06.CompleteFor`.
    pub open spec fn complete_for(scope: EvidenceScope<'_>, ev: SnapshotEvidence<'_>) -> bool {
        completion_eq(ev.completion, SnapshotCompletion::Complete)
            && outcome_eq(ev.outcome, SnapshotOutcome::Complete)
            && scope.account == ev.scope.account
            && scope.region == ev.scope.region
            && scope.service == ev.scope.service
    }

    /// Linear membership over the snapshot member set (spec-level so it reduces
    /// concretely on witnesses; the derived slice `contains` is exec-only).
    pub open spec fn contains(haystack: &[&str], needle: &str) -> bool {
        haystack.view().contains(needle)
    }

    /// Mirrors `AssessmentAib06.Classify`: unknown unless the snapshot is a complete
    /// scope-matching read; present if listed; deleted if in the historical id set;
    /// otherwise never-seen. Open spec so it reduces concretely on witnesses and can
    /// call the spec-level `complete_for` / `contains` helpers.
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

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================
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

/// Mirrors `AssessmentAib06.CompleteFor`.
#[cfg(not(inventory_verus))]
pub fn complete_for(scope: EvidenceScope<'_>, ev: SnapshotEvidence<'_>) -> bool {
    ev.completion == SnapshotCompletion::Complete
        && ev.outcome == SnapshotOutcome::Complete
        && scope.account == ev.scope.account
        && scope.region == ev.scope.region
        && scope.service == ev.scope.service
}

/// Linear membership over the snapshot member set; avoids slicing so the strict
/// `indexing_slicing` lint stays satisfied.
#[cfg(not(inventory_verus))]
pub fn contains(haystack: &[&str], needle: &str) -> bool {
    haystack.contains(&needle)
}

/// Mirrors `AssessmentAib06.Classify`.
#[cfg(not(inventory_verus))]
pub fn classify(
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

// =====================================================================
// Trusted rollups over the verified `classify` core (both configs).
// =====================================================================

/// Why a rollup could not be computed. Cost overflow is not an error: it is
/// reported as an unknown cost (`None`), matching `AssessmentAib06.DeletedCost`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OrphanCostError {
    #[error("allocation failed while indexing orphan-cost evidence")]
    AllocationFailure,
}

/// Hashed view of the snapshot members and the historical id set, so each row
/// is classified in O(1) instead of scanning both slices.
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

    /// Same decision order as [`classify`] once the scope is known complete:
    /// present if listed, deleted if historical, otherwise never-seen.
    fn classify(&self, row: OrphanRow<'_>, ev: SnapshotEvidence<'_>) -> Classification {
        if !complete_for(row.scope, ev) {
            Classification::Unknown
        } else if self.members.contains(row.resource_id) {
            Classification::Present
        } else if self.historical.contains(row.resource_id) {
            Classification::Deleted
        } else {
            Classification::NeverSeen
        }
    }
}

fn index_ids<'a>(ids: &[&'a str]) -> Result<std::collections::HashSet<&'a str>, OrphanCostError> {
    let mut set = std::collections::HashSet::new();
    set.try_reserve(ids.len())
        .map_err(|_| OrphanCostError::AllocationFailure)?;
    set.extend(ids.iter().copied());
    Ok(set)
}

/// Sum of the scaled amounts of rows classified `Deleted`, gated on the deleted
/// candidate's scope being a complete verified read. Mirrors
/// `AssessmentAib06.DeletedCost`: `Ok(None)` means the cost is unknown (snapshot
/// not a complete scope-matching read, or the sum overflowed), `Ok(Some(0))`
/// means no deleted spend. The body is a trusted rollup over the verified
/// `classify` core, so Verus skips it.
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
        .filter(|row| index.classify(*row, ev) == Classification::Deleted)
        .try_fold(0u64, |acc, row| acc.checked_add(row.amount_scaled)))
}

/// Classifies every row and attaches the deleted-cost rollup. Mirrors
/// `AssessmentAib06.Assess`: a complete scope-matching snapshot yields classified
/// rows and a numeric deleted cost; anything else yields unknown classifications
/// and an unknown cost. A row whose own scope is not covered by the snapshot is
/// `Unknown` and never carries a cost. One classification pass; the output is
/// preallocated with `try_reserve_exact`. Trusted rollup over the verified
/// `classify` core.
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
        let classification = index.classify(row, ev);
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
