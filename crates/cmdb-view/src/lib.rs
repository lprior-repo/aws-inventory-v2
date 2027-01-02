#![cfg_attr(
    test,
    allow(
        warnings,
        clippy::all,
        clippy::panic_in_result_fn,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::arithmetic_side_effects,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]
#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod database;
mod error;
mod graph;

pub use database::{Database, DatabaseSnapshot};
pub use error::ViewError;
pub use graph::{
    GraphConnection, GraphLimits, GraphNeighborhood, PathResult, ScopedTag, TagAffiliation,
    TagAffiliations,
};
pub use inventory_core::inventory::{ScopeOutcome, TagCoverage};
pub use inventory_graph::GraphError;

pub use inventory_read::pg::RecordVisitError;
pub use inventory_read::{ScanProgress, ServiceWait};
