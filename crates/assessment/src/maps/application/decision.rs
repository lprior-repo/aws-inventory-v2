#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn membership_edge_admitted_spec(grouped: bool, same_resource: bool) -> bool {
        grouped && same_resource
    }

    pub open spec fn known_outside_group_spec(
        graph_complete: bool,
        membership_observed: bool,
        has_gap: bool,
        has_rejection: bool,
    ) -> bool {
        graph_complete && membership_observed && !has_gap && !has_rejection
    }
}

#[cfg_attr(flux, flux::sig(fn(grouped: bool, same_resource: bool) -> bool[grouped && same_resource]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == membership_edge_admitted_spec(grouped, same_resource),
))]
pub(crate) const fn membership_edge_admitted(grouped: bool, same_resource: bool) -> bool {
    grouped && same_resource
}

#[cfg_attr(flux, flux::sig(fn(graph_complete: bool, membership_observed: bool, has_gap: bool, has_rejection: bool) -> bool[graph_complete && membership_observed && !has_gap && !has_rejection]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == known_outside_group_spec(
        graph_complete,
        membership_observed,
        has_gap,
        has_rejection,
    ),
))]
pub(crate) const fn known_outside_group(
    graph_complete: bool,
    membership_observed: bool,
    has_gap: bool,
    has_rejection: bool,
) -> bool {
    graph_complete && membership_observed && !has_gap && !has_rejection
}
