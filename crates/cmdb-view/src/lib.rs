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
