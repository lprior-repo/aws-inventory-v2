#![allow(
    dead_code,
    reason = "Integration targets import different subsets of this fixture"
)]

use inventory_assessment::history::h01::{Completeness, IdentitySchema, Snapshot};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{
        AccountId, Edge, Kind, Observation, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
        ScopeOutcome, ServiceId,
    },
    record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef},
};
use inventory_fleet_core::Partition;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn catalog() -> Result<RuntimeCatalog<'static>, Box<dyn std::error::Error>> {
    Ok(RuntimeCatalog::from_bytes(include_bytes!(
        "../../../../catalog/aws-api.catalog"
    ))?)
}

pub(crate) fn key(id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    key_in("123456789012", "us-east-1", "AWS::EC2::Instance", id)
}

pub(crate) fn key_in(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

pub(crate) fn scope() -> Result<ScopeKey, Box<dyn std::error::Error>> {
    scope_with_service("ec2")
}

pub(crate) fn scope_with_service(service: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    scope_for_operation(service, "DescribeInstances", "us-east-1")
}

pub(crate) fn scope_for_operation(
    service: &str,
    operation: &str,
    region: &str,
) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(region)?,
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        None,
    )?)
}

pub(crate) fn branch_scope(
    service: &str,
    operation: &str,
    branch: &str,
) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(scope_for_operation(service, operation, "us-east-1")?.with_branch(branch.to_owned())?)
}

pub(crate) fn observation(
    id: &str,
    fields: &[(u32, &str)],
) -> Result<Observation, Box<dyn std::error::Error>> {
    observation_with_key(key(id)?, fields)
}

pub(crate) fn observation_with_key(
    key: ResourceKey,
    fields: &[(u32, &str)],
) -> Result<Observation, Box<dyn std::error::Error>> {
    let mut builder = RecordBuilder::new(4096, 32, 10)?;
    builder.begin_map(None)?;
    fields.iter().try_for_each(|(field, value)| {
        builder.scalar(
            Some(KeyRef::Field(FieldId::new(*field)?)),
            ValueRef::Text(value),
        )?;
        Ok::<_, Box<dyn std::error::Error>>(())
    })?;
    builder.end()?;
    Ok(Observation::new(
        key,
        builder.finish()?,
        &Exclusions::none(),
        None,
    )?)
}

pub(crate) fn snapshot<'a>(
    partition: Partition,
    catalog: &RuntimeCatalog<'_>,
    selected_scopes: BTreeSet<ScopeKey>,
    scope_outcome: ScopeOutcome,
    observations: &'a [Observation],
    edges: &'a [Edge],
    snapshot_complete: Completeness,
    field_completeness: BTreeMap<FieldId, Completeness>,
    edge_completeness: Completeness,
) -> Result<Snapshot<'a>, Box<dyn std::error::Error>> {
    let identity_schema = IdentitySchema {
        version: 1,
        identity_fields: BTreeSet::from([FieldId::new(1)?]),
    };
    let scopes = selected_scopes
        .iter()
        .cloned()
        .map(|scope| (scope, scope_outcome))
        .collect();
    let scope_field_completeness = selected_scopes
        .iter()
        .cloned()
        .map(|scope| (scope, field_completeness.clone()))
        .collect();
    Ok(Snapshot {
        partition,
        identity_schema,
        selected_scopes,
        catalog_digest: *catalog.source_digest(),
        snapshot_complete,
        scope_field_completeness,
        field_completeness,
        edge_completeness,
        scopes,
        observations,
        edges,
    })
}
