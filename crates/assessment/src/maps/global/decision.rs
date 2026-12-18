#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EdgeTopology {
    #[cfg_attr(flux, flux::variant(EdgeTopology[0]))]
    SameRegion,
    #[cfg_attr(flux, flux::variant(EdgeTopology[1]))]
    CrossRegion,
    #[cfg_attr(flux, flux::variant(EdgeTopology[2]))]
    Ambiguous,
    #[cfg_attr(flux, flux::variant(EdgeTopology[3]))]
    Unresolved,
    #[cfg_attr(flux, flux::variant(EdgeTopology[4]))]
    UnverifiedClaim,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(same => ensures
    same == (from_region@ == target_region@),
))]
pub(crate) fn regions_match(from_region: &str, target_region: &str) -> bool {
    from_region == target_region
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == topology_for_resolution_spec(resolved, ambiguous, from_region, target_region),
    match result {
        EdgeTopology::SameRegion => resolved && from_region@ == target_region@,
        EdgeTopology::CrossRegion => resolved && from_region@ != target_region@,
        EdgeTopology::Ambiguous => !resolved && ambiguous,
        EdgeTopology::Unresolved => !resolved && !ambiguous,
        EdgeTopology::UnverifiedClaim => false,
    },
))]
pub(crate) fn topology_for_resolution(
    resolved: bool,
    ambiguous: bool,
    from_region: &str,
    target_region: &str,
) -> EdgeTopology {
    if resolved {
        if regions_match(from_region, target_region) {
            EdgeTopology::SameRegion
        } else {
            EdgeTopology::CrossRegion
        }
    } else if ambiguous {
        EdgeTopology::Ambiguous
    } else {
        EdgeTopology::Unresolved
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == topology_for_edge_status_spec(verified_resolved, ambiguous, unresolved, from_region, target_region),
        match result {
            EdgeTopology::SameRegion => !unresolved && !ambiguous && verified_resolved
                && from_region@ == target_region@,
            EdgeTopology::CrossRegion => !unresolved && !ambiguous && verified_resolved
                && from_region@ != target_region@,
            EdgeTopology::Ambiguous => !unresolved && ambiguous,
            EdgeTopology::Unresolved => unresolved,
            EdgeTopology::UnverifiedClaim => !unresolved && !ambiguous && !verified_resolved,
        },
    )
)]
pub(crate) fn topology_for_edge_status(
    verified_resolved: bool,
    ambiguous: bool,
    unresolved: bool,
    from_region: &str,
    target_region: &str,
) -> EdgeTopology {
    if !unresolved && !ambiguous && verified_resolved {
        topology_for_resolution(true, false, from_region, target_region)
    } else {
        let same_region = regions_match(from_region, target_region);
        #[cfg(inventory_verus)]
        proof! { assert(same_region == (from_region@ == target_region@)); }
        let result = topology_for_decision(verified_resolved, ambiguous, unresolved, same_region);
        #[cfg(inventory_verus)]
        proof! {
            assert(result == topology_for_decision_spec(verified_resolved, ambiguous, unresolved, same_region));
            assert(topology_for_decision_spec(verified_resolved, ambiguous, unresolved, same_region)
                == topology_for_edge_status_spec(
                    verified_resolved,
                    ambiguous,
                    unresolved,
                    from_region,
                    target_region,
                ));
        }
        result
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(verified_resolved: bool, ambiguous: bool, unresolved: bool, same_region: bool) -> EdgeTopology[
        if unresolved { 3 }
        else if ambiguous { 2 }
        else if verified_resolved { if same_region { 0 } else { 1 } }
        else { 4 }
    ])
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == topology_for_decision_spec(verified_resolved, ambiguous, unresolved, same_region),
))]
fn topology_for_decision(
    verified_resolved: bool,
    ambiguous: bool,
    unresolved: bool,
    same_region: bool,
) -> EdgeTopology {
    if unresolved {
        EdgeTopology::Unresolved
    } else if ambiguous {
        EdgeTopology::Ambiguous
    } else if verified_resolved {
        if same_region {
            EdgeTopology::SameRegion
        } else {
            EdgeTopology::CrossRegion
        }
    } else {
        EdgeTopology::UnverifiedClaim
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn topology_for_decision_spec(
        verified_resolved: bool,
        ambiguous: bool,
        unresolved: bool,
        same_region: bool,
    ) -> EdgeTopology {
        if unresolved {
            EdgeTopology::Unresolved
        } else if ambiguous {
            EdgeTopology::Ambiguous
        } else if verified_resolved {
            if same_region {
                EdgeTopology::SameRegion
            } else {
                EdgeTopology::CrossRegion
            }
        } else {
            EdgeTopology::UnverifiedClaim
        }
    }
    pub open spec fn topology_for_resolution_spec(
        resolved: bool,
        ambiguous: bool,
        from_region: &str,
        target_region: &str,
    ) -> EdgeTopology {
        if resolved {
            if from_region@ == target_region@ {
                EdgeTopology::SameRegion
            } else {
                EdgeTopology::CrossRegion
            }
        } else if ambiguous {
            EdgeTopology::Ambiguous
        } else {
            EdgeTopology::Unresolved
        }
    }

    pub open spec fn topology_for_edge_status_spec(
        verified_resolved: bool,
        ambiguous: bool,
        unresolved: bool,
        from_region: &str,
        target_region: &str,
    ) -> EdgeTopology {
        if unresolved {
            EdgeTopology::Unresolved
        } else if ambiguous {
            EdgeTopology::Ambiguous
        } else if verified_resolved {
            topology_for_resolution_spec(true, false, from_region, target_region)
        } else {
            EdgeTopology::UnverifiedClaim
        }
    }

    proof fn same_region_stays_same(from_region: &str, target_region: &str)
        requires from_region@ == target_region@,
        ensures topology_for_resolution_spec(true, false, from_region, target_region)
            == EdgeTopology::SameRegion,
    {
        assert(from_region@ == target_region@);
    }

    proof fn different_region_is_cross_region(from_region: &str, target_region: &str)
        requires from_region@ != target_region@,
        ensures topology_for_resolution_spec(true, false, from_region, target_region)
            == EdgeTopology::CrossRegion,
    {
    }

    proof fn ambiguous_resolution_stays_ambiguous(from_region: &str, target_region: &str)
        ensures topology_for_resolution_spec(false, true, from_region, target_region)
            == EdgeTopology::Ambiguous,
    {
    }

    proof fn unresolved_resolution_stays_unresolved(from_region: &str, target_region: &str)
        ensures topology_for_resolution_spec(false, false, from_region, target_region)
            == EdgeTopology::Unresolved,
    {
    }
}


