use std::sync::Arc;

use inventory_core::{
    catalog::runtime::{CallablePlan, RelationshipPlan, RuntimeCatalog},
    inventory::{
        DiscoveryContext, Kind, Observation, Region, RegionId, ResourceKey, UnresolvedReference,
    },
    record::{Record, RecordRead, ValueRef},
};

use crate::{SweepError, record, resource_projection};

use super::assembly::{MAX_PAGE_REFERENCES, MAX_PAGE_ROWS};

mod emission;
mod relations;

pub(crate) use emission::{EmissionScope, emission_identity, emission_tags};

#[cfg(test)]
use inventory_core::{
    catalog::runtime::RelationSource,
    inventory::{ReferenceTarget, ResourceId},
};

pub(crate) struct IdentityScope<'a, 'catalog> {
    pub catalog: &'a RuntimeCatalog<'catalog>,
    pub identity_context: record::IdentityContext<'a>,
    pub plan: &'a CallablePlan<'catalog>,
    pub region: &'a Region,
    pub request: &'a Record,
}

pub(crate) struct ReferenceScope<'a, 'catalog> {
    pub catalog: &'a RuntimeCatalog<'catalog>,
    pub plan: &'a CallablePlan<'catalog>,
    pub home: &'a RegionId,
    pub request: &'a Record,
    pub parent: Option<&'a ResourceKey>,
}

pub(crate) struct RowIdentity {
    key: ResourceKey,
    name: Option<Arc<str>>,
}

impl AsRef<ResourceKey> for RowIdentity {
    fn as_ref(&self) -> &ResourceKey {
        &self.key
    }
}

pub(super) fn identities(
    scope: IdentityScope<'_, '_>,
    rows: &[impl RecordRead],
    contexts: &[DiscoveryContext],
) -> Result<Vec<RowIdentity>, SweepError> {
    check_rows(rows, contexts)?;
    let mut identities = Vec::new();
    identities.try_reserve(rows.len())?;
    rows.iter().zip(contexts).try_for_each(|(row, ancestry)| {
        let key = primary_key(&scope, row, ancestry)?;
        let name = resource_name(scope.catalog, &key.kind, row)?;
        identities.push(RowIdentity { key, name });
        Ok::<_, SweepError>(())
    })?;
    Ok(identities)
}

pub(super) fn observations(
    rows: Vec<Record>,
    identities: Vec<RowIdentity>,
    exclusions: &inventory_core::record::Exclusions,
    precedence: u16,
) -> Result<Vec<Observation>, SweepError> {
    if rows.len() > MAX_PAGE_ROWS || rows.len() != identities.len() {
        return Err(SweepError::Operation(
            "rows and observation identities exceed bounds or have different lengths",
        ));
    }
    let mut observations = Vec::new();
    observations.try_reserve(rows.len())?;
    rows.into_iter()
        .zip(identities)
        .try_for_each(|(row, identity)| {
            observations.push(
                Observation::new(identity.key, row, exclusions, identity.name)?
                    .with_facet_precedence(precedence),
            );
            Ok::<_, SweepError>(())
        })?;
    Ok(observations)
}

fn check_rows(rows: &[impl RecordRead], contexts: &[DiscoveryContext]) -> Result<(), SweepError> {
    if rows.len() > MAX_PAGE_ROWS {
        return Err(SweepError::Operation(
            "page exceeds the atomic observation bound",
        ));
    }
    if contexts.len() != rows.len() {
        return Err(SweepError::Operation(
            "row contexts and observations have different lengths",
        ));
    }
    Ok(())
}

pub(super) fn tags(
    plan: &CallablePlan<'_>,
    rows: &[Record],
    observations: &[impl AsRef<ResourceKey>],
) -> Result<Vec<inventory_core::inventory::TagObservation>, SweepError> {
    let Some(tags) = plan.tags() else {
        return Ok(Vec::new());
    };
    emission::tag_observations(tags, rows, observations)
}

#[cfg(test)]
pub(super) fn observation(
    scope: IdentityScope<'_, '_>,
    row: Record,
    ancestry: &DiscoveryContext,
) -> Result<Observation, SweepError> {
    let key = primary_key(&scope, &row, ancestry)?;
    let name = resource_name(scope.catalog, &key.kind, &row)?;
    Ok(
        Observation::new(key, row, scope.plan.hash_exclusions(), name)?
            .with_facet_precedence(scope.plan.facet_precedence()),
    )
}

fn primary_key(
    scope: &IdentityScope<'_, '_>,
    row: &dyn RecordRead,
    ancestry: &DiscoveryContext,
) -> Result<ResourceKey, SweepError> {
    let account = scope.identity_context.account;
    let id = primary_id(scope, row, ancestry)?;
    let kind = resource_projection::classify(scope.plan, row)?;
    record::trusted_arn::validate_kind_arn(&kind, id.as_str())?;
    Ok(ResourceKey {
        account: account.clone(),
        region: scope.region.clone(),
        kind,
        id,
    })
}

fn primary_id(
    scope: &IdentityScope<'_, '_>,
    row: &dyn RecordRead,
    ancestry: &DiscoveryContext,
) -> Result<inventory_core::inventory::ResourceId, SweepError> {
    let validation = record::IdentityTextValidation::Modeled(scope.plan.identity_text("primary")?);
    record::resource_id_validated(
        row,
        scope.plan.identity(),
        Some(record::IdentityContext {
            ..scope.identity_context
        }),
        ancestry,
        scope.request,
        &validation,
    )
}

fn resource_name(
    catalog: &RuntimeCatalog<'_>,
    kind: &inventory_core::inventory::Kind,
    row: &dyn RecordRead,
) -> Result<Option<Arc<str>>, SweepError> {
    let Some(path) = catalog.name_path(kind) else {
        return Ok(None);
    };
    match record::path_value(row.root(), &path.path)? {
        None | Some(ValueRef::Null) => Ok(None),
        Some(ValueRef::Text(value)) => Ok(Some(Arc::<str>::from(value))),
        Some(_) => Err(SweepError::Operation(
            "reviewed resource name has non-text value",
        )),
    }
}

pub(crate) fn references(
    scope: &ReferenceScope<'_, '_>,
    rows: &[Record],
    observations: &[impl AsRef<ResourceKey>],
) -> Result<Vec<UnresolvedReference>, SweepError> {
    let mut output = Vec::new();
    const MAX_CACHED_KINDS: usize = 8;
    let max_cached_kinds = if rows.len().min(observations.len()) <= 1 {
        0
    } else {
        MAX_CACHED_KINDS
    };
    let mut supported_by_kind: Vec<(&Kind, Vec<&RelationshipPlan>)> = Vec::new();
    rows.iter()
        .zip(observations)
        .try_for_each(|(row, observation)| {
            let key = observation.as_ref();
            let context = relations::Context {
                row,
                request: scope.request,
                observation,
                home: scope.home,
                parent: scope.parent,
            };
            if let Some((_, supported)) = supported_by_kind
                .iter()
                .find(|(kind, _)| *kind == &key.kind)
            {
                context.append_supported_plan(
                    scope.plan,
                    supported,
                    &mut output,
                    MAX_PAGE_REFERENCES,
                )?;
            } else if supported_by_kind.len() < max_cached_kinds {
                let mut supported = Vec::new();
                context.append_plan_recording(
                    scope.catalog,
                    scope.plan,
                    &mut output,
                    MAX_PAGE_REFERENCES,
                    &mut supported,
                )?;
                supported_by_kind.try_reserve(1)?;
                supported_by_kind.push((&key.kind, supported));
            } else {
                context.append_plan(scope.catalog, scope.plan, &mut output, MAX_PAGE_REFERENCES)?;
            }
            append_trust(&mut output, scope, key, row)
        })?;
    Ok(output)
}

fn append_trust(
    output: &mut Vec<UnresolvedReference>,
    scope: &ReferenceScope<'_, '_>,
    key: &ResourceKey,
    row: &Record,
) -> Result<(), SweepError> {
    let trust = resource_projection::trust_references(scope.catalog, scope.plan, key, row)?;
    if output
        .len()
        .checked_add(trust.len())
        .is_none_or(|count| count > MAX_PAGE_REFERENCES)
    {
        return Err(SweepError::Operation(
            "page exceeds the atomic reference bound",
        ));
    }
    output.try_reserve(trust.len())?;
    output.extend(trust);
    Ok(())
}

#[cfg(test)]
#[path = "rows/facet_tests.rs"]
mod facet_tests;

#[cfg(test)]
#[path = "rows/request_relation_tests.rs"]
mod request_relation_tests;

#[cfg(test)]
#[path = "rows/trust_tests.rs"]
mod trust_tests;

#[cfg(test)]
#[path = "rows/constraint_dispatch_tests.rs"]
mod constraint_dispatch_tests;

#[cfg(test)]
#[path = "rows/typed_capabilities_tests.rs"]
mod typed_capabilities_tests;

#[cfg(test)]
#[path = "rows/ownership_tests.rs"]
mod ownership_tests;
