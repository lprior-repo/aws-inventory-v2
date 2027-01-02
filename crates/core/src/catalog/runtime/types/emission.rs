use super::{IdentityPlan, ItemPlan, KindClassificationPlan, ResourceProjectionPlan, TagPlan};
use crate::{inventory::Kind, record::Exclusions};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceEmissionPlan {
    pub(crate) key: Box<str>,
    pub(crate) kind: Kind,
    pub(crate) items: ItemPlan,
    pub(crate) identity: IdentityPlan,
    pub(crate) tags: Option<TagPlan>,
    pub(crate) exclusions: Exclusions,
    pub(crate) projection: Option<ResourceProjectionPlan>,
    pub(crate) classification: Option<KindClassificationPlan>,
}

pub(crate) struct PrimaryEmissionInput<'a> {
    pub(crate) kind: &'a Kind,
    pub(crate) items: &'a ItemPlan,
    pub(crate) identity: &'a IdentityPlan,
    pub(crate) tags: Option<&'a TagPlan>,
    pub(crate) exclusions: &'a Exclusions,
    pub(crate) projection: Option<&'a ResourceProjectionPlan>,
    pub(crate) classification: Option<&'a KindClassificationPlan>,
}

impl ResourceEmissionPlan {
    pub(crate) fn primary(input: PrimaryEmissionInput<'_>) -> Self {
        Self {
            key: "primary".into(),
            kind: input.kind.clone(),
            items: input.items.clone(),
            identity: input.identity.clone(),
            tags: input.tags.cloned(),
            exclusions: input.exclusions.clone(),
            projection: input.projection.cloned(),
            classification: input.classification.cloned(),
        }
    }
    #[must_use]
    pub fn key(&self) -> &str {
        &self.key
    }
    #[must_use]
    pub const fn kind(&self) -> &Kind {
        &self.kind
    }
    #[must_use]
    pub const fn items(&self) -> &ItemPlan {
        &self.items
    }
    #[must_use]
    pub const fn identity(&self) -> &IdentityPlan {
        &self.identity
    }
    #[must_use]
    pub const fn tags(&self) -> Option<&TagPlan> {
        self.tags.as_ref()
    }
    #[must_use]
    pub const fn hash_exclusions(&self) -> &Exclusions {
        &self.exclusions
    }
    #[must_use]
    pub const fn projection(&self) -> Option<&ResourceProjectionPlan> {
        self.projection.as_ref()
    }
    #[must_use]
    pub const fn classification(&self) -> Option<&KindClassificationPlan> {
        self.classification.as_ref()
    }
    #[must_use]
    pub fn emits_kind(&self, kind: &Kind) -> bool {
        self.kind() == kind
            || self.classification().is_some_and(|classification| {
                classification
                    .variants
                    .iter()
                    .any(|(_, candidate)| candidate == kind)
            })
    }

    pub fn matches_observed_kind(
        &self,
        kind: &Kind,
        record: &crate::record::Record,
    ) -> Result<bool, super::super::RuntimeCatalogError> {
        if !self.emits_kind(kind) {
            return Ok(false);
        }
        self.classification().map_or_else(
            || Ok(self.kind() == kind),
            |classification| classification.classify(record).map(|actual| actual == kind),
        )
    }
}

pub const MAX_RESOURCE_EMISSIONS: usize = 8;

const _: () = assert!(MAX_RESOURCE_EMISSIONS > 0);
const _: () = assert!(
    MAX_RESOURCE_EMISSIONS
        .checked_mul(super::super::MAX_PLANS)
        .is_some()
);
