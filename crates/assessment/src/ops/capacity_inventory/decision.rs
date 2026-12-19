#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(kani)]
#[path = "proofs.rs"]
mod proofs;

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn every_member_covered(projected: Seq<bool>, expected_count: nat) -> bool {
        projected.len() == expected_count
            && forall|index: int| 0 <= index < projected.len() ==> projected[index]
    }

    pub closed spec fn totals_publishable(complete: bool, totals_complete: bool) -> bool {
        complete ==> totals_complete
    }

    proof fn unique_count_has_complete_coverage(projected: Seq<bool>, expected_count: nat)
        requires
            projected.len() == expected_count,
            forall|index: int| 0 <= index < projected.len() ==> projected[index],
        ensures every_member_covered(projected, expected_count),
    {
        assert forall|index: int| 0 <= index < projected.len() implies projected[index] by {
        }
    }

    proof fn incomplete_total_cannot_be_reported_complete(
        complete: bool,
        totals_complete: bool,
    )
        requires !totals_complete,
        ensures !totals_publishable(complete, totals_complete),
    {
        assert(!complete);
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) fn census_identity_matches(
    left: (&str, &str, &str, &str),
    right: (&str, &str, &str, &str),
) -> bool {
    identity_components_match(left, right)
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn identity_components_match_spec(
        left: (&str, &str, &str, &str),
        right: (&str, &str, &str, &str),
    ) -> bool {
        left.0@ == right.0@
            && left.1@ == right.1@
            && left.2@ == right.2@
            && left.3@ == right.3@
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
pub(crate) fn identity_component_matches(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(account_matches: bool, region_matches: bool,
    kind_matches: bool, id_matches: bool)
    -> bool[account_matches && region_matches && kind_matches && id_matches]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (account_matches && region_matches && kind_matches && id_matches),
))]
pub(crate) fn identity_components_all_match(
    account_matches: bool,
    region_matches: bool,
    kind_matches: bool,
    id_matches: bool,
) -> bool {
    account_matches && region_matches && kind_matches && id_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == identity_components_match_spec(left, right),
))]
pub(crate) fn identity_components_match(
    left: (&str, &str, &str, &str),
    right: (&str, &str, &str, &str),
) -> bool {
    let account_matches = identity_component_matches(left.0, right.0);
    let region_matches = identity_component_matches(left.1, right.1);
    let kind_matches = identity_component_matches(left.2, right.2);
    let id_matches = identity_component_matches(left.3, right.3);
    identity_components_all_match(account_matches, region_matches, kind_matches, id_matches)
}
