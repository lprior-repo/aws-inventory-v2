#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod database;
mod error;
mod graph;

pub use database::native::{
    NativeFilter, NativeHeader, NativeHeaderPage, NativePageBudget, NativeReadContract,
    NativeReadError, NativeReadOptions, NativeReader, NativeSnapshot,
};
pub use database::{
    Database, DatabaseCounts, DatabaseSnapshot, EdgeCursor, EdgePage, EdgePageRequest, LodSummary,
    MAX_PAGE_LIMIT, PageCursor, PageRequest, ResourceFilter, ResourcePage, ResourceRow,
    ResourceRowPage, ResourceTag, ScopeFreshness, ScopeFreshnessReport, ScopeOutcomeCounts,
    StoredResource, StoredTagObservation, TagFilter, is_postgres_url,
};
pub use error::ViewError;
pub use graph::{
    GraphConnection, GraphEdge, GraphLimits, GraphNeighborhood, GraphNode, PathResult, ScopedTag,
    TagAffiliation, TagAffiliations,
};
pub use inventory_core::inventory::{ScopeOutcome, TagCoverage};
pub use inventory_graph::GraphError;
