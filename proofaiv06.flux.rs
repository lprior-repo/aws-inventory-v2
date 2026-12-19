#![cfg(flux)]

#[path = "crates/assessment/src/maps/application/decision.rs"]
mod production_application_decision;

#[cfg_attr(flux, flux::sig(fn(grouped: bool, same_resource: bool) -> bool[grouped && same_resource]))]
fn application_membership_edge(grouped: bool, same_resource: bool) -> bool {
    production_application_decision::membership_edge_admitted(grouped, same_resource)
}

#[cfg_attr(flux, flux::sig(fn(graph_complete: bool, membership_observed: bool, has_gap: bool, has_rejection: bool) -> bool[graph_complete && membership_observed && !has_gap && !has_rejection]))]
fn application_resource_is_known_outside(
    graph_complete: bool,
    membership_observed: bool,
    has_gap: bool,
    has_rejection: bool,
) -> bool {
    production_application_decision::known_outside_group(
        graph_complete,
        membership_observed,
        has_gap,
        has_rejection,
    )
}
