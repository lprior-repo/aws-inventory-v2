use std::time::Duration;

pub(crate) use inventory_relationships::schema::{
    KindNode, KindRelation, OntologyModel, SchemaFold, fold_ontology,
};

pub(crate) const MAX_EDGES_SCANNED: usize = 200_000;
pub(crate) const SCAN_BUDGET: Duration = Duration::from_secs(20);

pub(crate) type RelationSample =
    inventory_relationships::topology::RelationSample<inventory_read::model::GraphNode>;
