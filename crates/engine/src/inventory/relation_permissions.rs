mod bindings;
mod dependencies;
pub(in crate::inventory) mod provenance;
mod source_authority;
mod stages;
mod trust;

mod typed;
use super::{PageCommit, StoreError};

#[derive(Debug, thiserror::Error)]
pub enum PermissionError {
    #[error("schema or stored data is invalid: {0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Record(#[from] inventory_core::record::RecordError),
    #[error(transparent)]
    Domain(#[from] inventory_core::inventory::InventoryError),
    #[error(transparent)]
    Catalog(#[from] inventory_core::catalog::CatalogError),
    #[error(transparent)]
    RuntimeCatalog(#[from] inventory_core::catalog::runtime::RuntimeCatalogError),
}
pub(super) use dependencies::{edge_references, reference_dependencies};
use inventory_core::{
    catalog::runtime::{
        ReferenceOwnerRule, RelationScope, RelationSource, RelationshipPlan, ResourceEmissionPlan,
        RuntimeCatalog,
    },
    inventory::{Edge, Kind, Observation, Region, ResourceKey, UnresolvedReference},
    record::{FieldId, MapRef, ValueRef},
};
pub(super) use provenance::ReferenceProvenance;
pub(super) use source_authority::{SourceAuthority, page_authority};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use typed::{reference_matches_observation, rule_reference, source_matches};

type Operations = BTreeMap<String, BTreeMap<String, stages::Stages>>;

#[derive(Clone, Debug)]
struct Authority {
    relations: Vec<RelationshipPlan>,
    trust: Vec<trust::TrustRule>,
    emissions: Vec<ResourceEmissionPlan>,
}

#[derive(Clone, Debug)]
pub(super) struct Permissions {
    catalog: Arc<[u8]>,
    operations: Operations,
    relations: BTreeMap<Kind, Vec<RelationshipPlan>>,
    trust: Vec<trust::TrustRule>,
    lookup_paths: BTreeMap<Kind, BTreeSet<Vec<FieldId>>>,
}

impl Permissions {
    pub(super) fn new(bytes: &[u8], catalog: &RuntimeCatalog<'_>) -> Result<Self, PermissionError> {
        let mut operations: Operations = BTreeMap::new();
        for plan in catalog.plans() {
            operations
                .entry(plan.service_name().to_owned())
                .or_default()
                .insert(
                    plan.operation_name().to_owned(),
                    stages::Stages::compile(catalog, plan)?,
                );
        }
        let mut relations: BTreeMap<Kind, Vec<RelationshipPlan>> = BTreeMap::new();
        for relation in catalog.relationships() {
            relations
                .entry(relation.source_kind.clone())
                .or_default()
                .push(relation.clone());
        }
        let trust: Vec<_> = operations
            .values()
            .flat_map(|item_operations| item_operations.values())
            .flat_map(|stages| stages.authority.trust.iter().cloned())
            .collect();
        let lookup_paths = lookup_paths(&relations, &trust);
        Ok(Self {
            catalog: Arc::from(bytes),
            operations,
            relations,
            trust,
            lookup_paths,
        })
    }

    pub(super) fn catalog(&self) -> &[u8] {
        &self.catalog
    }

    fn checked_stage(
        &self,
        lease: &super::WorkLease,
    ) -> Result<(&Authority, stages::Output), PermissionError> {
        let scope = lease.scope();
        self.operations
            .get(scope.service().as_str())
            .and_then(|operations| operations.get(scope.operation().as_str()))
            .ok_or_else(unreviewed)?
            .checked(scope, lease.bindings())
    }

    fn authority(&self, lease: &super::WorkLease) -> Result<&Authority, PermissionError> {
        let (authority, output) = self.checked_stage(lease)?;
        if output != stages::Output::Metadata {
            return Err(unreviewed());
        }
        Ok(authority)
    }
    pub(super) fn is_tag_endpoint(&self, lease: &super::WorkLease) -> bool {
        matches!(self.checked_stage(lease), Ok((_, stages::Output::Tags)))
    }

    pub(super) fn validate_completion(
        &self,
        lease: &super::WorkLease,
    ) -> Result<(), PermissionError> {
        self.checked_stage(lease).map(|_| ())
    }

    pub(super) fn validate_page(&self, page: &PageCommit) -> Result<(), PermissionError> {
        let (authority, output) = self.checked_stage(&page.lease)?;
        if output != stages::Output::Metadata {
            if !page.observations.is_empty()
                || !page.unresolved.is_empty()
                || !page.edges.is_empty()
                || (output != stages::Output::Tags && !page.tags.is_empty())
            {
                return Err(unreviewed());
            }
            return Ok(());
        }
        if page.unresolved.is_empty() && page.edges.is_empty() {
            return Ok(());
        }
        let sources: BTreeMap<_, _> = page
            .observations
            .iter()
            .map(|observation| (observation.key(), observation))
            .collect();
        if sources.len() != page.observations.len() {
            return Err(PermissionError::Invalid(
                "duplicate relationship source observations",
            ));
        }
        for reference in &page.unresolved {
            let source = sources.get(&reference.from).ok_or_else(unreviewed)?;
            authority.reference(&page.lease, source, reference)?;
        }
        for edge in &page.edges {
            let source = sources.get(&edge.from).ok_or_else(unreviewed)?;
            let target = sources.get(&edge.to).ok_or_else(unreviewed)?;
            authority.edge(&page.lease, source, target, edge)?;
        }
        Ok(())
    }

    pub(super) fn lookup_paths(&self, kind: &Kind) -> Option<&BTreeSet<Vec<FieldId>>> {
        self.lookup_paths.get(kind)
    }

    pub(super) fn is_parent_reference(&self, reference: &UnresolvedReference) -> bool {
        self.relations
            .get(&reference.from.kind)
            .is_some_and(|rules| {
                rules.iter().any(|rule| {
                    rule.source == RelationSource::Parent && matches_reference(rule, reference)
                })
            })
    }

    pub(super) fn validate_reference(
        &self,
        reference: &UnresolvedReference,
    ) -> Result<(), PermissionError> {
        if self
            .relations
            .get(&reference.from.kind)
            .is_some_and(|rules| rules.iter().any(|rule| matches_reference(rule, reference)))
            || self.trust.iter().any(|rule| rule.reference(reference))
        {
            Ok(())
        } else {
            Err(unreviewed())
        }
    }
}

fn lookup_paths(
    relations: &BTreeMap<Kind, Vec<RelationshipPlan>>,
    trust: &[trust::TrustRule],
) -> BTreeMap<Kind, BTreeSet<Vec<FieldId>>> {
    relations
        .values()
        .flatten()
        .filter(|rule| {
            matches!(
                rule.target_mode,
                inventory_core::catalog::runtime::RelationTargetMode::SelectedFields
                    | inventory_core::catalog::runtime::RelationTargetMode::SelectedRootText
            )
        })
        .flat_map(|rule| {
            rule.target_kinds
                .iter()
                .map(move |kind| (kind.clone(), rule.target_path.to_vec()))
        })
        .chain(
            trust
                .iter()
                .map(|rule| (rule.target_kind().clone(), rule.target_path().to_vec())),
        )
        .fold(BTreeMap::new(), |mut paths, (kind, path)| {
            paths.entry(kind).or_default().insert(path);
            paths
        })
}

impl Authority {
    fn reference(
        &self,
        lease: &super::WorkLease,
        source: &Observation,
        reference: &UnresolvedReference,
    ) -> Result<(), PermissionError> {
        for rule in &self.relations {
            if matches_reference(rule, reference) && source_matches(rule, lease, source, reference)?
            {
                return Ok(());
            }
        }
        for rule in &self.trust {
            if rule.reference(reference)
                && rule.declares(source, reference.target.value().as_str())?
            {
                return Ok(());
            }
        }
        Err(unreviewed())
    }

    fn edge(
        &self,
        lease: &super::WorkLease,
        source: &Observation,
        target: &Observation,
        edge: &Edge,
    ) -> Result<(), PermissionError> {
        for rule in &self.relations {
            let Some(reference) = rule_reference(rule, lease, source, target, edge)? else {
                continue;
            };
            if reference_matches_observation(&reference, target, lease.bindings())? {
                return Ok(());
            }
        }
        for rule in &self.trust {
            if rule.edge(edge)
                && rule.declares(source, edge.to.id.as_str())?
                && rule.target_matches(target, edge.to.id.as_str())?
            {
                return Ok(());
            }
        }
        Err(unreviewed())
    }
}

#[must_use]
pub fn admits_reference(rule: &RelationshipPlan, reference: &UnresolvedReference) -> bool {
    matches_reference(rule, reference)
}

fn matches_reference(rule: &RelationshipPlan, reference: &UnresolvedReference) -> bool {
    let target = &reference.target;
    rule.source_kind == reference.from.kind
        && rule.relation == reference.relation
        && rule.edge_source == reference.source
        && target_kind_matches(rule, target.kind())
        && rule.target_path.as_ref() == target.path()
        && rule.target_mode == target.mode()
        && rule.components.len() == target.components().len()
        && rule
            .components
            .iter()
            .zip(target.components())
            .all(|(item_rule, term)| {
                item_rule.target_mode == term.mode && item_rule.target_path == term.path
            })
        && rule.target_kinds.len() == target.candidate_kinds().len()
        && rule
            .target_kinds
            .iter()
            .all(|kind| target.candidate_kinds().contains(kind))
        && owner_matches(OwnerMatch {
            rule,
            from: &reference.from,
            account: target.account(),
            region: target.region(),
            value: target.value().as_str(),
        })
}

fn target_kind_matches(rule: &RelationshipPlan, kind: &Kind) -> bool {
    if rule.source == RelationSource::Parent {
        rule.target_kinds.contains(kind)
    } else {
        rule.target_kind == *kind
    }
}

struct OwnerMatch<'a> {
    rule: &'a RelationshipPlan,
    from: &'a ResourceKey,
    account: &'a inventory_core::inventory::AccountId,
    region: &'a Region,
    value: &'a str,
}

fn owner_matches(OwnerMatch { rule, from, account, region, value }: OwnerMatch<'_>) -> bool {
    match &rule.owner {
        ReferenceOwnerRule::ExecutionAccount => {
            account == &from.account
                && execution_arn_matches(from, region, value)
                && execution_scope_matches(rule.scope, from, region, value)
        }
        ReferenceOwnerRule::Arn(owner) => {
            source_partition_matches(from, owner.partition.as_str())
                && owner.owner(value, &from.region).is_ok_and(
                    |(expected_account, expected_region)| {
                        expected_account == *account && expected_region == *region
                    },
                )
        }
    }
}

fn execution_scope_matches(
    scope: RelationScope,
    from: &ResourceKey,
    region: &Region,
    value: &str,
) -> bool {
    match scope {
        RelationScope::AccountRegion => region == &from.region,
        RelationScope::Account => *region == Region::Global,
        RelationScope::HomeRegion => match &from.region {
            Region::Regional(home) => {
                matches!(region, Region::Regional(target) if target == home)
            }
            Region::Global => false,
        },
        RelationScope::ArnRegion => {
            value.starts_with("arn:") && matches!(region, Region::Regional(_))
        }
        RelationScope::UrlRegion => true,
    }
}

fn source_partition_matches(from: &ResourceKey, partition: &str) -> bool {
    if !from.id.as_str().starts_with("arn:") {
        return true;
    }
    execution_arn_matches(from, &from.region, from.id.as_str())
        && from.id.as_str().split(':').nth(1) == Some(partition)
}

fn execution_arn_matches(from: &ResourceKey, region: &Region, value: &str) -> bool {
    if !value.starts_with("arn:") {
        return true;
    }
    if value.len() > 4096 || !value.is_ascii() {
        return false;
    }
    let mut parts = value.splitn(6, ':');
    if parts.next() != Some("arn") {
        return false;
    }
    let Some(partition @ ("aws" | "aws-cn" | "aws-us-gov")) = parts.next() else {
        return false;
    };
    if from.id.as_str().starts_with("arn:") && from.id.as_str().split(':').nth(1) != Some(partition)
    {
        return false;
    }
    let Some(service) = parts.next() else {
        return false;
    };
    if service.is_empty()
        || !service
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return false;
    }
    let expected_region = match region {
        Region::Global => "",
        Region::Regional(regional_region) => regional_region.as_str(),
    };
    let Some(arn_region) = parts.next() else {
        return false;
    };
    if !arn_region.is_empty() && arn_region != expected_region {
        return false;
    }
    let Some(account) = parts.next() else {
        return false;
    };
    if !account.is_empty() && account != from.account.as_str() {
        return false;
    }
    parts.next().is_some_and(|resource| {
        !resource.is_empty()
            && !resource.bytes().any(|byte| {
                byte.is_ascii_control() || byte.is_ascii_whitespace() || matches!(byte, b'*' | b'?')
            })
    })
}

pub(super) fn scalar<'a>(
    root: MapRef<'a>,
    path: &[FieldId],
) -> Result<Option<ValueRef<'a>>, PermissionError> {
    let Some((last, parents)) = path.split_last() else {
        return Ok(root.get_name("$")?);
    };
    let parent =
        parents
            .iter()
            .try_fold(Some(root), |current, field| -> Result<_, PermissionError> {
                match current
                    .map(|map| map.get_field(*field))
                    .transpose()?
                    .flatten()
                {
                    Some(ValueRef::Map(map)) => Ok(Some(map)),
                    Some(ValueRef::Null)
                    | Some(ValueRef::Bool(_))
                    | Some(ValueRef::Int(_))
                    | Some(ValueRef::Float(_))
                    | Some(ValueRef::Text(_))
                    | Some(ValueRef::Bytes(_))
                    | Some(ValueRef::Time(_))
                    | Some(ValueRef::List(_))
                    | None => Ok(None),
                }
            })?;
    Ok(parent
        .map(|map| map.get_field(*last))
        .transpose()?
        .flatten())
}

fn unreviewed() -> PermissionError {
    PermissionError::Invalid("relationship evidence is not permitted by the checked catalog")
}

#[cfg(test)]
mod tests;
