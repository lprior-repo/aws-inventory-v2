#[path = "commit/edges.rs"]
pub(super) mod edges;
mod references_tail;

pub(super) use references_tail::{edge_source, reference_path, reference_scope};

