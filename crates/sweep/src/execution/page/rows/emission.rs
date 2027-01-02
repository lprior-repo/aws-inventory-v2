use super::{
    DiscoveryContext, IdentityScope, Record, RecordRead, ResourceKey, SweepError, record,
    resource_name,
};
use inventory_core::{catalog::runtime::ResourceEmissionPlan, inventory::TagObservation};

pub(crate) struct EmissionScope<'a, 'catalog> {
    pub identity: IdentityScope<'a, 'catalog>,
    pub emission: &'a ResourceEmissionPlan,
    pub ancestry: &'a DiscoveryContext,
}

pub(crate) fn emission_identity(
    scope: EmissionScope<'_, '_>,
    row: &dyn RecordRead,
) -> Result<super::RowIdentity, SweepError> {
    let key = emission_key(&scope, row)?;
    let name = resource_name(scope.identity.catalog, &key.kind, row)?;
    Ok(super::RowIdentity { key, name })
}

pub(crate) fn emission_tags(
    emission: &ResourceEmissionPlan,
    rows: &[Record],
    observations: &[impl AsRef<ResourceKey>],
) -> Result<Vec<TagObservation>, SweepError> {
    let Some(tags) = emission.tags() else {
        return Ok(Vec::new());
    };
    tag_observations(tags, rows, observations)
}

fn emission_key(
    scope: &EmissionScope<'_, '_>,
    row: &dyn RecordRead,
) -> Result<ResourceKey, SweepError> {
    let account = scope.identity.identity_context.account.clone();
    let id = emission_id(scope, row)?;
    let kind = match scope.emission.classification() {
        Some(classification) => classification.classify(row)?.clone(),
        None => scope.emission.kind().clone(),
    };
    record::trusted_arn::validate_kind_arn(&kind, id.as_str())?;
    Ok(ResourceKey {
        account,
        region: scope.identity.region.clone(),
        kind,
        id,
    })
}

fn emission_id(
    scope: &EmissionScope<'_, '_>,
    row: &dyn RecordRead,
) -> Result<inventory_core::inventory::ResourceId, SweepError> {
    let validation = record::IdentityTextValidation::Modeled(
        scope.identity.plan.identity_text(scope.emission.key())?,
    );
    record::resource_id_validated(
        row,
        scope.emission.identity(),
        Some(record::IdentityContext {
            ..scope.identity.identity_context
        }),
        scope.ancestry,
        scope.identity.request,
        &validation,
    )
}

pub(super) fn tag_observations(
    tags: &inventory_core::catalog::runtime::TagPlan,
    rows: &[Record],
    observations: &[impl AsRef<ResourceKey>],
) -> Result<Vec<TagObservation>, SweepError> {
    if rows.len() != observations.len() {
        return Err(SweepError::Operation(
            "tag rows and observations have different lengths",
        ));
    }
    let mut snapshots = Vec::new();
    let mut count = 0_usize;
    for (row, observation) in rows.iter().zip(observations) {
        append_tags(&mut snapshots, &mut count, row, observation, tags)?;
    }
    Ok(snapshots)
}

fn append_tags(
    snapshots: &mut Vec<TagObservation>,
    count: &mut usize,
    row: &Record,
    observation: &impl AsRef<ResourceKey>,
    tags: &inventory_core::catalog::runtime::TagPlan,
) -> Result<(), SweepError> {
    let snapshot = record::tag_observation(row, observation.as_ref(), tags)?;
    *count = count
        .checked_add(snapshot.tags().len())
        .filter(|item_count| *item_count <= 50_000)
        .ok_or(SweepError::Operation(
            "page exceeds the atomic tag pair bound",
        ))?;
    snapshots.try_reserve(1)?;
    snapshots.push(snapshot);
    Ok(())
}
