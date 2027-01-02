use super::{
    Comparability, IdentityMismatch, RelationshipComparison, compare_relationship_revisions,
};
use crate::history::h03::{
    ConfigurationComparison, ConfigurationComparisonError, ConfigurationSnapshot, TagComparison,
    compare_configuration_snapshots,
};
use inventory_core::inventory::UnresolvedReference;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub struct RelationshipRevision<'revision, 'observations, 'catalog> {
    pub configuration: ConfigurationSnapshot<'revision, 'observations, 'catalog>,
    pub unresolved: &'revision [UnresolvedReference],
}

impl<'revision, 'observations, 'catalog> RelationshipRevision<'revision, 'observations, 'catalog> {
    #[must_use]
    pub const fn plain(
        configuration: ConfigurationSnapshot<'revision, 'observations, 'catalog>,
    ) -> Self {
        Self {
            configuration,
            unresolved: &[],
        }
    }

    new_from_fields!(pub const (
        configuration: ConfigurationSnapshot<'revision, 'observations, 'catalog>,
        unresolved: &'revision [UnresolvedReference],
    ));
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
        &BTreeSet::new(),
    )?;
    require_comparable(&configuration.history.comparability, &configuration.tags)?;
    let relationships = compare_relationship_revisions(
        prior.configuration.snapshot,
        prior.unresolved,
        current.configuration.snapshot,
        current.unresolved,
        prior.configuration.catalog,
        current.configuration.catalog,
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
        Some(present_reason) => Err(RelationshipRevisionError::Incompatible(present_reason)),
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
