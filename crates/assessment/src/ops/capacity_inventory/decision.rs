#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn complete_scope_projection_spec(
        scope_complete: bool,
        evidenced_count: nat,
        projected_count: nat,
        duplicate_count: nat,
    ) -> bool {
        !scope_complete || (projected_count == evidenced_count && duplicate_count == 0)
    }

    pub open spec fn unresolved_relationship_retained_spec(
        relationship_unresolved: bool,
        retained_in_unresolved: bool,
    ) -> bool {
        !relationship_unresolved || retained_in_unresolved
    }

    pub open spec fn total_is_complete_spec(
        scope_complete: bool,
        issue: bool,
        overflow: bool,
    ) -> bool {
        scope_complete && !issue && !overflow
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, evidenced_count: usize, projected_count: usize,
    duplicate_count: usize) -> bool[!scope_complete || (projected_count == evidenced_count
        && duplicate_count == 0)]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == complete_scope_projection_spec(
        scope_complete, evidenced_count as nat, projected_count as nat, duplicate_count as nat,
    ),
))]
pub(crate) fn complete_scope_projection(
    scope_complete: bool,
    evidenced_count: usize,
    projected_count: usize,
    duplicate_count: usize,
) -> bool {
    !scope_complete || (projected_count == evidenced_count && duplicate_count == 0)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(relationship_unresolved: bool, retained_in_unresolved: bool) -> bool[
    !relationship_unresolved || retained_in_unresolved]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == unresolved_relationship_retained_spec(
        relationship_unresolved, retained_in_unresolved,
    ),
))]
pub(crate) fn unresolved_relationship_retained(
    relationship_unresolved: bool,
    retained_in_unresolved: bool,
) -> bool {
    !relationship_unresolved || retained_in_unresolved
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(scope_complete: bool, issue: bool, overflow: bool) -> bool[
    scope_complete && !issue && !overflow]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == total_is_complete_spec(scope_complete, issue, overflow),
))]
pub(crate) fn total_is_complete(scope_complete: bool, issue: bool, overflow: bool) -> bool {
    scope_complete && !issue && !overflow
}

#[cfg(inventory_verus)]
verus! {
    proof fn complete_scope_projection_has_every_member(
        scope_complete: bool,
        evidenced_count: nat,
        projected_count: nat,
        duplicate_count: nat,
    )
        requires
            complete_scope_projection_spec(
                scope_complete, evidenced_count, projected_count, duplicate_count,
            ),
            scope_complete,
        ensures
            projected_count == evidenced_count,
            duplicate_count == 0,
    {
    }

    proof fn unresolved_relationship_is_retained(
        relationship_unresolved: bool,
        retained_in_unresolved: bool,
    )
        requires
            unresolved_relationship_retained_spec(relationship_unresolved, retained_in_unresolved),
            relationship_unresolved,
        ensures retained_in_unresolved,
    {
    }

    proof fn incomplete_scope_is_not_complete_total(
        scope_complete: bool,
        issue: bool,
        overflow: bool,
    )
        requires !total_is_complete_spec(scope_complete, issue, overflow),
        ensures
            !(scope_complete && !issue && !overflow),
    {
    }
}
