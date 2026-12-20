#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn selected_matches_projected_spec(selected: usize, projected: usize) -> bool {
        selected == projected
    }

    pub open spec fn anchored_findings_are_linked_spec(linked: usize, anchored: usize) -> bool {
        linked == anchored
    }

    pub open spec fn within_render_limit_spec(actual: usize, limit: usize) -> bool {
        actual <= limit
    }

    pub open spec fn window_entries_render_spec(entries: usize, rendered: usize) -> bool {
        entries == rendered
    }

    pub open spec fn external_assets_absent_spec(src: bool, href_network: bool) -> bool {
        !src && !href_network
    }
}

#[cfg_attr(flux, flux::sig(fn(selected: usize, projected: usize) -> bool[selected == projected]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == selected_matches_projected_spec(selected as int, projected as int),))]
pub(crate) fn selected_matches_projected(selected: usize, projected: usize) -> bool {
    selected == projected
}

#[cfg_attr(flux, flux::sig(fn(linked: usize, anchored: usize) -> bool[linked == anchored]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == anchored_findings_are_linked_spec(linked as int, anchored as int),))]
pub(crate) fn anchored_findings_are_linked(linked: usize, anchored: usize) -> bool {
    linked == anchored
}

#[cfg_attr(flux, flux::sig(fn(actual: usize, limit: usize) -> bool[actual <= limit]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(within => ensures within == within_render_limit_spec(actual as int, limit as int),))]
pub(crate) fn within_render_limit(actual: usize, limit: usize) -> bool {
    actual <= limit
}

#[cfg_attr(flux, flux::sig(fn(entries: usize, rendered: usize) -> bool[entries == rendered]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == window_entries_render_spec(entries as int, rendered as int),))]
pub(crate) fn window_entries_rendered(entries: usize, rendered: usize) -> bool {
    entries == rendered
}

/// A network asset reference is one carrying an external `src`/`href` target.
/// Self-contained documents must decide against every such reference.
#[cfg_attr(flux, flux::sig(fn(src: bool, href_network: bool) -> bool[!src && !href_network]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(absent => ensures absent == external_assets_absent_spec(src, href_network),))]
pub(crate) fn external_assets_absent(src: bool, href_network: bool) -> bool {
    !src && !href_network
}

