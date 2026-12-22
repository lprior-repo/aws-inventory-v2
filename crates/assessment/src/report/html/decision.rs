#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn escape_code_spec(code: u32) -> u8 {
        if code == 38 { 1 }
        else if code == 60 { 2 }
        else if code == 62 { 3 }
        else if code == 34 { 4 }
        else if code == 39 { 5 }
        else { 0 }
    }

    pub open spec fn within_render_limit_spec(actual: usize, limit: usize) -> bool {
        actual <= limit
    }

    pub open spec fn window_entries_render_spec(entries: int, rendered: int) -> bool {
        entries == rendered
    }

    pub open spec fn external_assets_absent_spec(src: bool, href_network: bool) -> bool {
        !src && !href_network
    }
}

#[cfg_attr(flux, flux::sig(fn(code: u32) -> u8[if code == 38 { 1 } else if code == 60 { 2 } else if code == 62 { 3 } else if code == 34 { 4 } else if code == 39 { 5 } else { 0 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == escape_code_spec(code as int),))]
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn escape_code(code: u32) -> u8 {
    match code {
        38 => 1,
        60 => 2,
        62 => 3,
        34 => 4,
        39 => 5,
        _ => 0,
    }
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

#[cfg_attr(flux, flux::sig(fn(src: bool, href_network: bool) -> bool[!src && !href_network]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(absent => ensures absent == external_assets_absent_spec(src, href_network),))]
pub(crate) fn external_assets_absent(src: bool, href_network: bool) -> bool {
    !src && !href_network
}
