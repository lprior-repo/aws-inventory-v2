pub(in crate::inventory) mod exclusions;
pub(in crate::inventory) mod merge;
pub(in crate::inventory) mod relations;

use super::StoreError;
use inventory_core::inventory::{Observation, ResourceId, UnresolvedReference};

pub(super) struct Aggregate {
    pub(super) observation: Observation,
    pub(super) references: Vec<(
        UnresolvedReference,
        Option<ResourceId>,
        super::relation_permissions::ReferenceProvenance,
    )>,
}

