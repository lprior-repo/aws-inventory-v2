use super::{
    Comparability, IdentityMismatch, RelationshipComparison, compare_relationship_revisions,
};
use crate::history::h03::{
    ConfigurationComparison, ConfigurationComparisonError, ConfigurationSnapshot, TagComparison,
    compare_configuration_snapshots,
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{TagObservation, UnresolvedReference},
};
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub struct RelationshipRevision<'revision, 'observations, 'catalog> {
    pub configuration: ConfigurationSnapshot<'revision, 'observations>,
    pub tags: &'revision [TagObservation],
    pub unresolved: &'revision [UnresolvedReference],
    pub catalog: &'revision RuntimeCatalog<'catalog>,
}

impl<'revision, 'observations, 'catalog> RelationshipRevision<'revision, 'observations, 'catalog> {
    pub const fn plain(
        configuration: ConfigurationSnapshot<'revision, 'observations>,
        catalog: &'revision RuntimeCatalog<'catalog>,
    ) -> Self {
        Self {
            configuration,
            tags: &[],
            unresolved: &[],
            catalog,
        }
    }

    pub const fn new(
        configuration: ConfigurationSnapshot<'revision, 'observations>,
        tags: &'revision [TagObservation],
        unresolved: &'revision [UnresolvedReference],
        catalog: &'revision RuntimeCatalog<'catalog>,
    ) -> Self {
        Self {
            configuration,
            tags,
            unresolved,
            catalog,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparableRevisionPair {
    pub configuration: ConfigurationComparison,
    pub relationships: RelationshipComparison,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RelationshipRevisionError {
    #[error("configuration comparison failed: {0}")]
    Configuration(#[from] ConfigurationComparisonError),
    #[error("relationship revision pair is incompatible: {0:?}")]
    Incompatible(IdentityMismatch),
}

pub fn compare_revision_pair(
    prior: RelationshipRevision<'_, '_, '_>,
    current: RelationshipRevision<'_, '_, '_>,
) -> Result<ComparableRevisionPair, RelationshipRevisionError> {
    let configuration = compare_configuration_snapshots(
        &prior.configuration,
        &current.configuration,
        prior.tags,
        current.tags,
        prior.catalog,
        current.catalog,
        &BTreeSet::new(),
    )?;
    require_comparable(&configuration.history.comparability, &configuration.tags)?;
    let relationships = compare_relationship_revisions(
        prior.configuration.snapshot,
        prior.unresolved,
        current.configuration.snapshot,
        current.unresolved,
        prior.catalog,
        current.catalog,
    );
    require_comparable(&relationships.comparability, &configuration.tags)?;
    Ok(ComparableRevisionPair {
        configuration,
        relationships,
    })
}

fn require_comparable(
    comparability: &Comparability,
    tags: &TagComparison,
) -> Result<(), RelationshipRevisionError> {
    let reason = match (comparability, tags) {
        (Comparability::Incompatible(reason), _) => Some(reason.clone()),
        (_, TagComparison::Incompatible(reason)) => Some(reason.clone()),
        _ => None,
    };
    match reason {
        Some(reason) => Err(RelationshipRevisionError::Incompatible(reason)),
        None => Ok(()),
    }
}

pub fn publish_revision_pair(
    prior: RelationshipRevision<'_, '_, '_>,
    current: RelationshipRevision<'_, '_, '_>,
    published: &mut Option<ComparableRevisionPair>,
) -> Result<(), RelationshipRevisionError> {
    *published = None;
    *published = Some(compare_revision_pair(prior, current)?);
    Ok(())
}
