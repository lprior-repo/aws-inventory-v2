#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{MAX_GRAPH_EDGES, MAX_GRAPH_EVIDENCE, MAX_GRAPH_NODES};

#[cfg_attr(
    flux,
    flux::sig(fn(nodes: usize, edges: usize, evidence: usize) -> bool[nodes <= 2000 && edges <= 4000 && evidence <= 16384])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (nodes <= 2000 && edges <= 4000 && evidence <= 16384),
    )
)]
pub(crate) fn bounds_admitted(nodes: usize, edges: usize, evidence: usize) -> bool {
    nodes <= MAX_GRAPH_NODES && edges <= MAX_GRAPH_EDGES && evidence <= MAX_GRAPH_EVIDENCE
}
