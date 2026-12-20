use inventory_core::inventory::{Relation, ResourceKey, ScopeOutcome};

use super::u01::OwnershipStrategy;
use super::u02::{Confidence, DirectCandidate, OwnerId, SourceRef, SupportingFact};
use super::u03::{
    AccountClass, CandidateOrigin, InheritanceCandidate, InheritanceConflictReason, InheritanceHop,
    InheritanceOutcome, UnknownEvidence,
};

pub(crate) mod decision;

/// Operational disposition of an ownership outcome. Incomplete evidence is
/// never collapsed into the conclusive `Unowned` negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationalOwnerStatus {
    Assigned,
    Unowned,
    NotAssigned,
    Unknown,
    Conflicting,
}

/// A borrowing explanation of the owner selected by the real inheritance
/// engine. It adds no precedence rules and retains the engine's evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectedOwner<'a> {
    owner: &'a OwnerId,
    source_strategy: OwnershipStrategy,
    priority: u8,
    source_ref: &'a SourceRef,
    direct_candidate: Option<&'a DirectCandidate>,
    origin: CandidateOrigin,
    hops: &'a [InheritanceHop],
    corroborating_candidates: &'a [InheritanceCandidate],
    lower_candidates: &'a [InheritanceCandidate],
    unsupported_relations: &'a [Relation],
    evidence_coverage: Option<ScopeOutcome>,
}

impl<'a> SelectedOwner<'a> {
    fn from_candidate(
        selected: &'a InheritanceCandidate,
        corroborating_candidates: &'a [InheritanceCandidate],
        lower_candidates: &'a [InheritanceCandidate],
        unsupported_relations: &'a [Relation],
    ) -> Self {
        Self {
            owner: selected.owner(),
            source_strategy: selected.source_strategy(),
            priority: selected.priority(),
            source_ref: selected.source_ref(),
            direct_candidate: selected.direct_candidate(),
            origin: selected.origin(),
            hops: selected.hops(),
            corroborating_candidates,
            lower_candidates,
            unsupported_relations,
            evidence_coverage: None,
        }
    }

    pub fn owner(&self) -> &'a OwnerId {
        self.owner
    }

    pub const fn source_strategy(&self) -> OwnershipStrategy {
        self.source_strategy
    }

    pub const fn priority(&self) -> u8 {
        self.priority
    }

    pub fn source_ref(&self) -> &'a SourceRef {
        self.source_ref
    }

    pub const fn origin(&self) -> CandidateOrigin {
        self.origin
    }

    pub fn hops(&self) -> &'a [InheritanceHop] {
        self.hops
    }

    pub fn corroborating_candidates(&self) -> &'a [InheritanceCandidate] {
        self.corroborating_candidates
    }

    pub fn lower_candidates(&self) -> &'a [InheritanceCandidate] {
        self.lower_candidates
    }

    pub fn unsupported_relations(&self) -> &'a [Relation] {
        self.unsupported_relations
    }

    /// Directory outcomes carry one coverage value. Candidate outcomes keep
    /// coverage on their original direct evidence instead of inventing one.
    pub const fn evidence_coverage(&self) -> Option<ScopeOutcome> {
        self.evidence_coverage
    }

    pub const fn direct_candidate(&self) -> Option<&'a DirectCandidate> {
        self.direct_candidate
    }

    /// Confidence belongs to direct candidates only; directory evidence does
    /// not acquire a synthetic score.
    pub fn confidence(&self) -> Option<Confidence> {
        self.direct_candidate.map(|candidate| candidate.confidence)
    }

    pub fn supporting_facts(&self) -> &'a [SupportingFact] {
        self.direct_candidate
            .map_or(&[], |candidate| candidate.facts.as_ref())
    }
}

/// Complete operational explanation, including adverse and missing evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnerExplanation<'a> {
    Assigned(SelectedOwner<'a>),
    Unowned {
        visited: &'a [ResourceKey],
    },
    Unknown {
        known_candidates: &'a [InheritanceCandidate],
        evidence: &'a [UnknownEvidence],
        unsupported_relations: &'a [Relation],
    },
    Conflicting {
        candidates: &'a [InheritanceCandidate],
        reason: InheritanceConflictReason,
        cycle: Option<&'a [ResourceKey]>,
        evidence: &'a [UnknownEvidence],
    },
    NotAssigned {
        reason: AccountClass,
        suppressed_candidates: &'a [InheritanceCandidate],
    },
}

/// Pure, deterministic projection of the production inheritance outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OperationalOwner<'a> {
    outcome: &'a InheritanceOutcome,
}

impl<'a> OperationalOwner<'a> {
    pub const fn new(outcome: &'a InheritanceOutcome) -> Self {
        Self { outcome }
    }

    fn status_code(&self) -> u8 {
        let (has_owner, complete, has_conflict, assignment_permitted) = match self.outcome {
            InheritanceOutcome::Owner { .. }
            | InheritanceOutcome::Inherited { .. }
            | InheritanceOutcome::InheritedServiceOwner { .. } => (true, true, false, true),
            InheritanceOutcome::Unowned { .. } => (false, true, false, true),
            InheritanceOutcome::Unknown { .. } => (false, false, false, true),
            InheritanceOutcome::Conflicting { .. } => (false, false, true, true),
            InheritanceOutcome::NotAssigned { .. } => (false, false, false, false),
        };
        decision::operational_owner_status_code(
            has_owner,
            complete,
            has_conflict,
            assignment_permitted,
        )
    }

    pub fn status(&self) -> OperationalOwnerStatus {
        match self.status_code() {
            decision::OPERATIONAL_ASSIGNED => OperationalOwnerStatus::Assigned,
            decision::OPERATIONAL_UNOWNED => OperationalOwnerStatus::Unowned,
            decision::OPERATIONAL_UNKNOWN => OperationalOwnerStatus::Unknown,
            decision::OPERATIONAL_CONFLICTING => OperationalOwnerStatus::Conflicting,
            _ => OperationalOwnerStatus::NotAssigned,
        }
    }

    pub fn owner(&self) -> Option<&'a OwnerId> {
        if decision::owner_exposure_admitted(self.status_code()) {
            self.selected().map(|selected| selected.owner)
        } else {
            None
        }
    }

    pub fn selected(&self) -> Option<SelectedOwner<'a>> {
        match self.explanation() {
            OwnerExplanation::Assigned(selected) => Some(selected),
            _ => None,
        }
    }

    pub fn explanation(&self) -> OwnerExplanation<'a> {
        match self.outcome {
            InheritanceOutcome::Owner {
                selected,
                corroborating_candidates,
                lower_candidates,
                unsupported_relations,
            }
            | InheritanceOutcome::Inherited {
                selected,
                corroborating_candidates,
                lower_candidates,
                unsupported_relations,
            } => OwnerExplanation::Assigned(SelectedOwner::from_candidate(
                selected,
                corroborating_candidates,
                lower_candidates,
                unsupported_relations,
            )),
            InheritanceOutcome::InheritedServiceOwner {
                owner,
                source_strategy,
                priority,
                hops,
                source_ref,
                evidence_coverage,
                corroborating_candidates,
                lower_candidates,
                unsupported_relations,
            } => OwnerExplanation::Assigned(SelectedOwner {
                owner,
                source_strategy: *source_strategy,
                priority: *priority,
                source_ref,
                direct_candidate: None,
                origin: CandidateOrigin::ServiceOwnerDirectory,
                hops,
                corroborating_candidates,
                lower_candidates,
                unsupported_relations,
                evidence_coverage: Some(*evidence_coverage),
            }),
            InheritanceOutcome::Unowned { visited } => OwnerExplanation::Unowned { visited },
            InheritanceOutcome::Unknown {
                known_candidates,
                evidence,
                unsupported_relations,
            } => OwnerExplanation::Unknown {
                known_candidates,
                evidence,
                unsupported_relations,
            },
            InheritanceOutcome::Conflicting {
                candidates,
                reason,
                cycle,
                evidence,
            } => OwnerExplanation::Conflicting {
                candidates,
                reason: *reason,
                cycle: cycle.as_deref(),
                evidence,
            },
            InheritanceOutcome::NotAssigned {
                reason,
                suppressed_candidates,
            } => OwnerExplanation::NotAssigned {
                reason: *reason,
                suppressed_candidates,
            },
        }
    }
}
