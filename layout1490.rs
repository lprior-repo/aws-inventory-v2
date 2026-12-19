#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/maps/graph/decision.rs"]
pub mod graph_decision;
#[path = "crates/assessment/src/maps/layout/decision.rs"]
pub mod layout_decision;

mod maps {
    pub mod graph {
        pub use crate::graph_decision as decision;
        pub use self::decision::{MAX_GRAPH_EDGES, MAX_GRAPH_NODES};
    }

    pub mod layout {
        pub use crate::layout_decision as decision;
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.0@ == row.0@ && identity.1@ == row.1@
        && identity.2@ == row.2@ && identity.3@ == row.3@,
))]
fn project_identity<'a>(row: &'a maps::graph::decision::ResourceIdentity<'a>)
    -> maps::graph::decision::ResourceIdentity<'a>
{
    *row
}

fn main() {
    use maps::graph::decision::{
        compare_node_identity, find_identity, route_indices, ResourceIdentity, MAX_GRAPH_EDGES,
        MAX_GRAPH_NODES,
    };
    use maps::layout::decision::{
        MAX_LAYOUT_COLUMNS, MAX_LAYOUT_EDGES, MAX_LAYOUT_NODES, bounds_admitted, point_for_index,
    };

    assert_eq!(MAX_LAYOUT_NODES, MAX_GRAPH_NODES);
    assert_eq!(MAX_LAYOUT_EDGES, MAX_GRAPH_EDGES);
    assert!(bounds_admitted(MAX_LAYOUT_NODES, MAX_LAYOUT_EDGES));
    assert!(!bounds_admitted(MAX_LAYOUT_NODES + 1, MAX_LAYOUT_EDGES));
    assert!(!bounds_admitted(MAX_LAYOUT_NODES, MAX_LAYOUT_EDGES + 1));
    assert_eq!(point_for_index(0), (0, 0));
    assert_eq!(point_for_index(MAX_LAYOUT_COLUMNS - 1), (MAX_LAYOUT_COLUMNS - 1, 0));
    assert_eq!(point_for_index(MAX_LAYOUT_COLUMNS), (0, 1));
    assert_eq!(point_for_index(MAX_LAYOUT_COLUMNS + 1), (1, 1));

    let earlier: ResourceIdentity<'_> = (b"account", b"region", b"kind", b"r-a");
    let later: ResourceIdentity<'_> = (b"account", b"region", b"kind", b"r-b");
    let absent: ResourceIdentity<'_> = (b"account", b"region", b"kind", b"r-c");
    let rows = [&earlier, &later];
    assert_eq!(find_identity(&rows, earlier, project_identity), Ok(0));
    assert_eq!(find_identity(&rows, later, project_identity), Ok(1));
    assert_eq!(find_identity(&rows, absent, project_identity), Err(2));
    assert_eq!(
        route_indices(&rows, earlier, Some(later), true, project_identity).map(
            |(source_index, target_index)| (
                rows.get(source_index).map(|row| project_identity(*row)),
                target_index.and_then(|index| rows.get(index).map(|row| project_identity(*row))),
            ),
        ),
        Some((Some(earlier), Some(later))),
    );
    assert_eq!(
        route_indices(&rows, later, Some(earlier), false, project_identity),
        Some((1, None)),
    );
    assert_eq!(route_indices(&rows, absent, None, false, project_identity), None);
    assert_eq!(
        route_indices(&rows, earlier, Some(absent), true, project_identity),
        None,
    );
    let first_position = point_for_index(0);
    let second_position = point_for_index(1);
    assert_eq!(compare_node_identity(earlier, later), std::cmp::Ordering::Less);
    assert!(first_position.0 < second_position.0);
}
