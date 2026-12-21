#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! pdf_limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

pdf_limits! {
    pub const MAX_MAP_PDF_BYTES: usize = 2 * 1024 * 1024;
    pub const MAX_MAP_PDF_LINES: usize = 48;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(bytes: usize, lines: usize) -> bool[1024 <= bytes && bytes <= 2097152 && 1 <= lines && lines <= 48]))]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (bytes >= 1024 && bytes <= MAX_MAP_PDF_BYTES
        && lines >= 1 && lines <= MAX_MAP_PDF_LINES)
))]
pub(crate) fn limits_valid(bytes: usize, lines: usize) -> bool {
    if bytes < 1024 {
        return false;
    }
    if bytes > MAX_MAP_PDF_BYTES {
        return false;
    }
    if lines < 1 {
        return false;
    }
    if lines > MAX_MAP_PDF_LINES {
        return false;
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(actual: usize, limit: usize) -> bool[actual <= limit && limit <= 48]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (actual <= limit && limit <= MAX_MAP_PDF_LINES)
))]
pub(crate) fn page_admitted(actual: usize, limit: usize) -> bool {
    actual <= limit && limit <= MAX_MAP_PDF_LINES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(actual: usize, limit: usize) -> bool[actual <= limit && limit <= 2097152]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (actual <= limit && limit <= MAX_MAP_PDF_BYTES)
))]
pub(crate) fn output_admitted(actual: usize, limit: usize) -> bool {
    actual <= limit && limit <= MAX_MAP_PDF_BYTES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(nodes: usize, edges: usize, evidence: usize) -> bool[nodes <= 2000 && edges <= 4000 && evidence <= 16384]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (nodes <= crate::maps::graph::MAX_GRAPH_NODES
        && edges <= crate::maps::graph::MAX_GRAPH_EDGES
        && evidence <= crate::maps::graph::MAX_GRAPH_EVIDENCE)
))]
pub(crate) fn scene_counts_admitted(nodes: usize, edges: usize, evidence: usize) -> bool {
    nodes <= crate::maps::graph::MAX_GRAPH_NODES
        && edges <= crate::maps::graph::MAX_GRAPH_EDGES
        && evidence <= crate::maps::graph::MAX_GRAPH_EVIDENCE
}
