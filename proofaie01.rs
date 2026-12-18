#![forbid(unsafe_code)]

#[path = "/home/lewis/src/isoloated/ship.Tde3c6v7/land-absence2749/crates/assessment/src/evidence/e01/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn verified_complete_absence() -> (result: bool)
        ensures result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: true,
            identity_matches: true,
            source_matches: true,
            scope_complete: true,
            field_complete: true,
            fresh: true,
            empty: true,
            sweep_matches: true,
            bound: true,
        })
    }

    fn ineligible_subject_never_permits_absence() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: false,
            deployed: true,
            identity_matches: true,
            source_matches: true,
            scope_complete: true,
            field_complete: true,
            fresh: true,
            empty: true,
            sweep_matches: true,
            bound: true,
        })
    }

    fn excluded_subject_never_permits_absence() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: false,
            identity_matches: true,
            source_matches: true,
            scope_complete: true,
            field_complete: true,
            fresh: true,
            empty: true,
            sweep_matches: true,
            bound: true,
        })
    }

    fn wrong_subject_identity_never_permits_absence() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: true,
            identity_matches: false,
            source_matches: true,
            scope_complete: true,
            field_complete: true,
            fresh: true,
            empty: true,
            sweep_matches: true,
            bound: true,
        })
    }

    fn partial_or_failed_scope_never_permits_absence() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: true,
            identity_matches: true,
            source_matches: true,
            scope_complete: false,
            field_complete: true,
            fresh: true,
            empty: true,
            sweep_matches: true,
            bound: true,
        })
    }

    fn incomplete_field_never_permits_absence() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: true,
            identity_matches: true,
            source_matches: true,
            scope_complete: true,
            field_complete: false,
            fresh: true,
            empty: true,
            sweep_matches: true,
            bound: true,
        })
    }

    fn stale_observation_never_permits_absence() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: true,
            identity_matches: true,
            source_matches: true,
            scope_complete: true,
            field_complete: true,
            fresh: false,
            empty: true,
            sweep_matches: true,
            bound: true,
        })
    }

    fn same_sweep_is_required() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: true,
            identity_matches: true,
            source_matches: true,
            scope_complete: true,
            field_complete: true,
            fresh: true,
            empty: true,
            sweep_matches: false,
            bound: true,
        })
    }

    fn bound_matching_provenance_is_accepted_by_production_binding() -> (result: bool)
        ensures result,
    {
        production_decision::same_sweep_is_bound(true, true)
    }

    fn mismatched_sweep_is_rejected_by_production_binding() -> (result: bool)
        ensures !result,
    {
        production_decision::same_sweep_is_bound(false, true)
    }

    fn unbound_source_is_rejected_by_production_binding() -> (result: bool)
        ensures !result,
    {
        production_decision::same_sweep_is_bound(true, false)
    }

    fn provenance_must_be_bound() -> (result: bool)
        ensures !result,
    {
        production_decision::absence_is_permitted(production_decision::AbsenceGate {
            eligible: true,
            deployed: true,
            identity_matches: true,
            source_matches: true,
            scope_complete: true,
            field_complete: true,
            fresh: true,
            empty: true,
            sweep_matches: true,
            bound: false,
        })
    }

    fn main() {
        let _ = verified_complete_absence();
        let _ = partial_or_failed_scope_never_permits_absence();
        let _ = ineligible_subject_never_permits_absence();
        let _ = excluded_subject_never_permits_absence();
        let _ = wrong_subject_identity_never_permits_absence();
        let _ = incomplete_field_never_permits_absence();
        let _ = stale_observation_never_permits_absence();
        let _ = same_sweep_is_required();
        let _ = provenance_must_be_bound();
        let _ = bound_matching_provenance_is_accepted_by_production_binding();
        let _ = mismatched_sweep_is_rejected_by_production_binding();
        let _ = unbound_source_is_rejected_by_production_binding();
    }
}

#[cfg(flux)]
#[flux::sig(fn() -> bool[true])]
pub fn verified_complete_absence() -> bool {
    production_decision::absence_is_permitted(production_decision::AbsenceGate {
        eligible: true,
        deployed: true,
        identity_matches: true,
        source_matches: true,
        scope_complete: true,
        field_complete: true,
        fresh: true,
        empty: true,
        sweep_matches: true,
        bound: true,
    })
}

#[cfg(flux)]
#[flux::sig(fn() -> bool[true])]
fn matching_bound_provenance_is_accepted() -> bool {
    production_decision::same_sweep_is_bound(true, true)
}

#[cfg(flux)]
#[flux::sig(fn(sweep_matches: bool[@s], bound: bool[@b]) -> bool[s && b])]
fn production_binding(sweep_matches: bool, bound: bool) -> bool {
    production_decision::same_sweep_is_bound(sweep_matches, bound)
}

#[cfg(flux)]
#[flux::sig(fn() -> bool[false])]
fn mismatched_provenance_is_denied() -> bool {
    production_decision::same_sweep_is_bound(false, true)
}

#[cfg(flux)]
#[flux::sig(fn() -> bool[false])]
fn unbound_provenance_is_denied() -> bool {
    production_decision::same_sweep_is_bound(true, false)
}

#[cfg(flux)]
#[flux::sig(fn(gate: production_decision::AbsenceGate[@e, @d, @i, @s, @sc, @fc, @f, @em, @sm, @b]) -> bool[e && d && i && s && sc && fc && f && em && sm && b])]
fn verified_absence_gate(gate: production_decision::AbsenceGate) -> bool {
    production_decision::absence_is_permitted(gate)
}

#[cfg(not(any(inventory_verus, flux)))]
fn main() {
    assert!(production_decision::absence_is_permitted(production_decision::AbsenceGate {
        eligible: true,
        deployed: true,
        identity_matches: true,
        source_matches: true,
        scope_complete: true,
        field_complete: true,
        fresh: true,
        empty: true,
        sweep_matches: true,
        bound: true,
    }));
    assert!(!production_decision::absence_is_permitted(production_decision::AbsenceGate {
        eligible: true,
        deployed: true,
        identity_matches: true,
        source_matches: true,
        scope_complete: false,
        field_complete: true,
        fresh: true,
        empty: true,
        sweep_matches: true,
        bound: true,
    }));
    assert!(!production_decision::absence_is_permitted(production_decision::AbsenceGate {
        eligible: true,
        deployed: true,
        identity_matches: true,
        source_matches: true,
        scope_complete: true,
        field_complete: true,
        fresh: true,
        empty: true,
        sweep_matches: false,
        bound: true,
    }));
    assert!(!production_decision::same_sweep_is_bound(false, true));
    assert!(!production_decision::same_sweep_is_bound(true, false));
    assert!(production_decision::same_sweep_is_bound(true, true));
}
