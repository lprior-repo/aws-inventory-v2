#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! organization_limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

organization_limits! {
    pub const ORGANIZATION_KIND: &str = "AWS::Organizations::Organization";
    pub const ORGANIZATION_ACCOUNT_KIND: &str = "AWS::Organizations::Account";
    pub const ORGANIZATION_MEMBERSHIP_RELATION: &str = "IN_ORGANIZATION";
    pub const MAX_ORGANIZATION_EDGES: usize = crate::maps::graph::MAX_GRAPH_EDGES;
    const MAX_ORGANIZATION_EDGES_PLUS_ONE: usize = MAX_ORGANIZATION_EDGES + 1;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(edge_count: usize) -> bool[edge_count <= MAX_ORGANIZATION_EDGES])
)]
#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn edge_count_admitted_spec(edge_count: usize) -> bool {
        edge_count <= MAX_ORGANIZATION_EDGES
    }
}

#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == edge_count_admitted_spec(edge_count),
    )
)]
pub(crate) const fn edge_count_admitted(edge_count: usize) -> bool {
    edge_count <= MAX_ORGANIZATION_EDGES
}

#[cfg(not(inventory_verus))]
const _: () = assert!(edge_count_admitted(crate::maps::graph::MAX_GRAPH_EDGES));
#[cfg(not(inventory_verus))]
const _: () = assert!(!edge_count_admitted(MAX_ORGANIZATION_EDGES_PLUS_ONE));

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerEdgeDecision {
    #[cfg_attr(flux, flux::variant(OwnerEdgeDecision[0]))]
    Ignore,
    #[cfg_attr(flux, flux::variant(OwnerEdgeDecision[1]))]
    Candidate,
    #[cfg_attr(flux, flux::variant(OwnerEdgeDecision[2]))]
    Conflict,
    #[cfg_attr(flux, flux::variant(OwnerEdgeDecision[3]))]
    Unverified,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (kind@ == ORGANIZATION_KIND@),))]
pub(crate) fn is_organization_kind(kind: &str) -> bool {
    kind == ORGANIZATION_KIND
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (kind@ == ORGANIZATION_ACCOUNT_KIND@),))]
pub(crate) fn is_organization_account_kind(kind: &str) -> bool {
    kind == ORGANIZATION_ACCOUNT_KIND
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (relation@ == ORGANIZATION_MEMBERSHIP_RELATION@),))]
pub(crate) fn is_organization_membership_relation(relation: &str) -> bool {
    relation == ORGANIZATION_MEMBERSHIP_RELATION
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn owner_edge_decision_spec(
        relation_matches: bool,
        source_matches: bool,
        evidence_admitted: bool,
        resolved: bool,
        target_is_organization: bool,
    ) -> OwnerEdgeDecision {
        if !relation_matches || !source_matches {
            OwnerEdgeDecision::Ignore
        } else if !evidence_admitted || !resolved {
            OwnerEdgeDecision::Unverified
        } else if target_is_organization {
            OwnerEdgeDecision::Candidate
        } else {
            OwnerEdgeDecision::Conflict
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(
        relation_matches: bool,
        source_matches: bool,
        evidence_admitted: bool,
        resolved: bool,
        target_is_organization: bool,
    ) -> OwnerEdgeDecision[
        if !relation_matches || !source_matches { 0 }
        else if !evidence_admitted || !resolved { 3 }
        else if target_is_organization { 1 }
        else { 2 }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == owner_edge_decision_spec(
        relation_matches, source_matches, evidence_admitted, resolved, target_is_organization,
    ),
))]
pub(crate) fn classify_owner_edge(
    relation_matches: bool,
    source_matches: bool,
    evidence_admitted: bool,
    resolved: bool,
    target_is_organization: bool,
) -> OwnerEdgeDecision {
    if !relation_matches || !source_matches {
        OwnerEdgeDecision::Ignore
    } else if !evidence_admitted || !resolved {
        OwnerEdgeDecision::Unverified
    } else if target_is_organization {
        OwnerEdgeDecision::Candidate
    } else {
        OwnerEdgeDecision::Conflict
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn owner_assignment_complete_spec(
        snapshot_complete: bool,
        every_account_assigned: bool,
        every_evidence_admitted: bool,
    ) -> bool {
        snapshot_complete && every_account_assigned && every_evidence_admitted
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(snapshot_complete: bool, every_account_assigned: bool, every_evidence_admitted: bool) -> bool[
        snapshot_complete && every_account_assigned && every_evidence_admitted
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == owner_assignment_complete_spec(
        snapshot_complete, every_account_assigned, every_evidence_admitted,
    ),
))]
pub(crate) fn owner_assignment_complete(
    snapshot_complete: bool,
    every_account_assigned: bool,
    every_evidence_admitted: bool,
) -> bool {
    snapshot_complete && every_account_assigned && every_evidence_admitted
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn owner_assignment_admitted_spec(owner_found: bool, conflict: bool) -> bool {
        owner_found && !conflict
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(owner_found: bool, conflict: bool) -> bool[owner_found && !conflict])
)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == owner_assignment_admitted_spec(owner_found, conflict),
))]
pub(crate) fn owner_assignment_admitted(owner_found: bool, conflict: bool) -> bool {
    owner_found && !conflict
}

#[cfg(inventory_verus)]
verus! {
    proof fn unrelated_owner_edge_is_ignored() {
        assert(owner_edge_decision_spec(false, true, false, false, false) == OwnerEdgeDecision::Ignore);
        assert(owner_edge_decision_spec(true, false, false, false, false) == OwnerEdgeDecision::Ignore);
    }

    proof fn resolved_organization_owner_is_a_candidate() {
        assert(owner_edge_decision_spec(true, true, true, true, true) == OwnerEdgeDecision::Candidate);
    }

    proof fn unresolved_or_non_organization_owner_conflicts() {
        assert(owner_edge_decision_spec(true, true, true, false, false) == OwnerEdgeDecision::Unverified);
        assert(owner_edge_decision_spec(true, true, true, true, false) == OwnerEdgeDecision::Conflict);
        assert(owner_edge_decision_spec(true, true, false, true, false) == OwnerEdgeDecision::Unverified);
        assert(!owner_assignment_complete_spec(true, false, false));
    }

    proof fn complete_ownership_requires_complete_evidence() {
        assert(owner_assignment_complete_spec(true, true, true));
        assert(!owner_assignment_complete_spec(false, true, true));
        assert(!owner_assignment_complete_spec(true, false, true));
        assert(!owner_assignment_complete_spec(true, true, false));
    }

    proof fn a_unique_resolved_owner_is_admitted() {
        assert(owner_assignment_admitted_spec(true, false));
    }

    proof fn absent_or_conflicting_owner_is_not_admitted() {
        assert(!owner_assignment_admitted_spec(false, false));
        assert(!owner_assignment_admitted_spec(true, true));
        assert(!owner_assignment_admitted_spec(false, true));
    }

    proof fn organization_edge_bound_is_inclusive() {
        assert(MAX_ORGANIZATION_EDGES == crate::maps::graph::MAX_GRAPH_EDGES);
        assert(MAX_ORGANIZATION_EDGES_PLUS_ONE == crate::maps::graph::MAX_GRAPH_EDGES + 1);
        assert(edge_count_admitted_spec(MAX_ORGANIZATION_EDGES));
        assert(!edge_count_admitted_spec(MAX_ORGANIZATION_EDGES_PLUS_ONE));
    }
}
