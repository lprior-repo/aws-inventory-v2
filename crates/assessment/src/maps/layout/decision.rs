#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! layout_limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

layout_limits! {
    pub const MAX_LAYOUT_NODES: usize = crate::maps::graph::MAX_GRAPH_NODES;
    pub const MAX_LAYOUT_EDGES: usize = crate::maps::graph::MAX_GRAPH_EDGES;
    pub const MAX_LAYOUT_COLUMNS: usize = 64;
}

#[cfg_attr(flux, flux::sig(fn(node_count: usize, edge_count: usize) -> bool[node_count <= MAX_LAYOUT_NODES && edge_count <= MAX_LAYOUT_EDGES]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (node_count <= MAX_LAYOUT_NODES && edge_count <= MAX_LAYOUT_EDGES),
))]
pub(crate) fn bounds_admitted(node_count: usize, edge_count: usize) -> bool {
    node_count <= MAX_LAYOUT_NODES && edge_count <= MAX_LAYOUT_EDGES
}

#[cfg_attr(flux, flux::sig(fn(index: usize) -> (usize[index % MAX_LAYOUT_COLUMNS], usize[index / MAX_LAYOUT_COLUMNS])))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(point => ensures
    point.0 == index % MAX_LAYOUT_COLUMNS && point.1 == index / MAX_LAYOUT_COLUMNS,
))]
pub(crate) fn point_for_index(index: usize) -> (usize, usize) {
    (index % MAX_LAYOUT_COLUMNS, index / MAX_LAYOUT_COLUMNS)
}

#[cfg(kani)]
mod proofs {
    use super::{
        MAX_LAYOUT_COLUMNS, MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES, bounds_admitted, point_for_index,
    };

    #[kani::proof]
    fn layout_bounds_admit_exact_limits_and_reject_adjacent_values() {
        let nodes: usize = kani::any();
        let edges: usize = kani::any();
        let admitted = bounds_admitted(nodes, edges);
        assert_eq!(
            admitted,
            nodes <= MAX_LAYOUT_NODES && edges <= MAX_LAYOUT_EDGES
        );
        kani::cover!(nodes == MAX_LAYOUT_NODES && edges == MAX_LAYOUT_EDGES && admitted);
        kani::cover!(nodes == MAX_LAYOUT_NODES + 1 && edges == MAX_LAYOUT_EDGES && !admitted);
        kani::cover!(nodes == MAX_LAYOUT_NODES && edges == MAX_LAYOUT_EDGES + 1 && !admitted);
        kani::cover!(nodes == 0 && edges == 0 && admitted);
    }

    #[kani::proof]
    fn empty_index_maps_without_allocating_or_dividing_by_zero() {
        assert_eq!(MAX_LAYOUT_COLUMNS, 64);
        let point = point_for_index(0);
        assert_eq!(point, (0, 0));
        kani::cover!(point == (0, 0), "empty layout coordinate is origin");
    }

    #[kani::proof]
    fn coordinate_mapping_is_bounded_and_exact_at_adjacent_columns() {
        let index: usize = kani::any();
        let point = point_for_index(index);
        assert!(point.0 < MAX_LAYOUT_COLUMNS);
        assert_eq!(point.0, index % MAX_LAYOUT_COLUMNS);
        assert_eq!(point.1, index / MAX_LAYOUT_COLUMNS);
        kani::cover!(index == 0 && point == (0, 0), "first position is origin");
        kani::cover!(
            index == MAX_LAYOUT_COLUMNS - 1 && point == (MAX_LAYOUT_COLUMNS - 1, 0),
            "last position in first row"
        );
        kani::cover!(
            index == MAX_LAYOUT_COLUMNS && point == (0, 1),
            "first position in second row"
        );
        kani::cover!(
            index == usize::MAX,
            "maximal index is handled without coordinate overflow"
        );
    }
}
