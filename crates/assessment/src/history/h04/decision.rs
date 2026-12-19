#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn unresolved_reference_matches_spec(
        wildcard_match: bool,
        canonical_match: bool,
    ) -> bool {
        wildcard_match || canonical_match
    }

    pub(super) open spec fn source_scope_complete_spec(
        edge_complete: bool,
        applicable: bool,
        scopes_complete: bool,
    ) -> bool {
        edge_complete && applicable && scopes_complete
    }

    pub(super) open spec fn edge_addition_admitted_spec(
        base_present: bool,
        head_present: bool,
        base_complete: bool,
        base_unresolved: bool,
    ) -> bool {
        !base_present && head_present && base_complete && !base_unresolved
    }

    pub(super) open spec fn edge_removal_admitted_spec(
        base_present: bool,
        head_present: bool,
        head_complete: bool,
        head_unresolved: bool,
    ) -> bool {
        base_present && !head_present && head_complete && !head_unresolved
    }

    pub(super) open spec fn edge_removal_uncertain_spec(
        base_present: bool,
        head_present: bool,
        head_complete: bool,
        head_unresolved: bool,
    ) -> bool {
        base_present && !head_present && (head_unresolved || !head_complete)
    }

    pub(super) open spec fn edge_revision_action_spec(
        base_present: bool,
        head_present: bool,
        base_complete: bool,
        head_complete: bool,
        base_unresolved: bool,
        head_unresolved: bool,
    ) -> u8 {
        if edge_addition_admitted_spec(base_present, head_present, base_complete, base_unresolved) {
            ADDED
        } else if edge_removal_admitted_spec(base_present, head_present, head_complete, head_unresolved) {
            REMOVED
        } else if edge_removal_uncertain_spec(base_present, head_present, head_complete, head_unresolved) {
            UNCERTAIN_REMOVAL
        } else {
            NO_CHANGE
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const NO_CHANGE: u8 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const ADDED: u8 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const REMOVED: u8 = 2;
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) const UNCERTAIN_REMOVAL: u8 = 3;

#[cfg_attr(flux, flux::sig(fn(previous_conflict: bool, canonical_ids_agree: bool) -> bool[previous_conflict || !canonical_ids_agree]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(conflict => ensures
    conflict == (previous_conflict || !canonical_ids_agree),
))]
pub(super) fn canonical_identity_conflict(
    previous_conflict: bool,
    canonical_ids_agree: bool,
) -> bool {
    previous_conflict || !canonical_ids_agree
}

#[cfg_attr(flux, flux::sig(fn(canonical_ids_agree: bool) -> bool[canonical_ids_agree]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == canonical_ids_agree,
))]
pub(super) fn unresolved_reference_identity_admitted(canonical_ids_agree: bool) -> bool {
    canonical_ids_agree
}

#[cfg_attr(flux, flux::sig(fn(wildcard_match: bool, canonical_match: bool) -> bool[wildcard_match || canonical_match]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == unresolved_reference_matches_spec(wildcard_match, canonical_match),
))]
pub(super) fn unresolved_reference_matches(
    wildcard_match: bool,
    canonical_match: bool,
) -> bool {
    wildcard_match || canonical_match
}
#[cfg_attr(flux, flux::sig(fn(edge_complete: bool, applicable: bool, scopes_complete: bool) -> bool[edge_complete && applicable && scopes_complete]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures
    complete == source_scope_complete_spec(edge_complete, applicable, scopes_complete),
))]
pub(super) fn source_scope_complete(
    edge_complete: bool,
    applicable: bool,
    scopes_complete: bool,
) -> bool {
    edge_complete && applicable && scopes_complete
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, base_complete: bool, base_unresolved: bool) -> bool[!base_present && head_present && base_complete && !base_unresolved]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == edge_addition_admitted_spec(base_present, head_present, base_complete, base_unresolved),
))]
pub(super) fn edge_addition_admitted(
    base_present: bool,
    head_present: bool,
    base_complete: bool,
    base_unresolved: bool,
) -> bool {
    !base_present && head_present && base_complete && !base_unresolved
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, head_complete: bool, head_unresolved: bool) -> bool[base_present && !head_present && head_complete && !head_unresolved]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == edge_removal_admitted_spec(base_present, head_present, head_complete, head_unresolved),
))]
pub(super) fn edge_removal_admitted(
    base_present: bool,
    head_present: bool,
    head_complete: bool,
    head_unresolved: bool,
) -> bool {
    base_present && !head_present && head_complete && !head_unresolved
}

#[cfg_attr(flux, flux::sig(fn(base_present: bool, head_present: bool, head_complete: bool, head_unresolved: bool) -> bool[base_present && !head_present && (head_unresolved || !head_complete)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(uncertain => ensures
    uncertain == edge_removal_uncertain_spec(base_present, head_present, head_complete, head_unresolved),
))]
pub(super) fn edge_removal_uncertain(
    base_present: bool,
    head_present: bool,
    head_complete: bool,
    head_unresolved: bool,
) -> bool {
    base_present && !head_present && (head_unresolved || !head_complete)
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(
            base_present: bool,
            head_present: bool,
            base_complete: bool,
            head_complete: bool,
            base_unresolved: bool,
            head_unresolved: bool,
        ) -> u8 {
            action:
                (action == 1 && !base_present && head_present && base_complete && !base_unresolved)
                    || (action == 2 && base_present && !head_present && head_complete && !head_unresolved)
                    || (action == 3 && base_present && !head_present && (head_unresolved || !head_complete))
                    || (action == 0
                        && !(!base_present && head_present && base_complete && !base_unresolved)
                        && !(base_present && !head_present && head_complete && !head_unresolved)
                        && !(base_present && !head_present && (head_unresolved || !head_complete)))
        }
    )
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(action => ensures
    action == edge_revision_action_spec(
        base_present,
        head_present,
        base_complete,
        head_complete,
        base_unresolved,
        head_unresolved,
    ),
))]
pub(super) fn edge_revision_action(
    base_present: bool,
    head_present: bool,
    base_complete: bool,
    head_complete: bool,
    base_unresolved: bool,
    head_unresolved: bool,
) -> u8 {
    if edge_addition_admitted(base_present, head_present, base_complete, base_unresolved) {
        ADDED
    } else if edge_removal_admitted(base_present, head_present, head_complete, head_unresolved) {
        REMOVED
    } else if edge_removal_uncertain(base_present, head_present, head_complete, head_unresolved) {
        UNCERTAIN_REMOVAL
    } else {
        NO_CHANGE
    }
}

#[cfg_attr(flux, flux::sig(fn(change: u8) -> bool[change == ADDED || change == REMOVED || change == UNCERTAIN_REMOVAL || change == NO_CHANGE]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(known => ensures
    known == (change == ADDED || change == REMOVED || change == UNCERTAIN_REMOVAL || change == NO_CHANGE),
))]
pub(super) fn action_is_known(change: u8) -> bool {
    change == ADDED || change == REMOVED || change == UNCERTAIN_REMOVAL || change == NO_CHANGE
}
