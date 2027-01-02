#[cfg(test)]
#[path = "plans/identity_tests.rs"]
mod identity_tests;
#[path = "plans/metadata_fields.rs"]
mod metadata_fields;
#[cfg(test)]
#[path = "plans/pagination_tests.rs"]
mod pagination_tests;
use metadata_fields::{endpoint, protocol, purpose, review};
mod binding_alternatives;
mod bindings;
mod bounds;
mod capabilities;
mod context;
pub(in crate::catalog::runtime) use context::producers;
mod dependencies;
mod emissions;
mod fixed_input;
mod identity_text;
mod map_exclusions;
mod member_exclusions;
mod model_links;
mod page_codec;
mod protocol_check;
mod quota;
mod routing;
mod row_policy;
mod selection;
mod skips;
mod stages;
mod tag_endpoint;
mod tags;
mod validation;
pub(super) use model_links::validate as validate_model_links;
use page_codec::page;
#[cfg(test)]
use page_codec::token;
#[cfg(test)]
mod tests;
use super::super::types::{
    BindingPlan, BindingSource, BindingValue, CallablePlan, EndpointClass, EndpointException,
    EndpointPathMode, EndpointTemplate, IdentityPart, IdentityPatternCache, IdentityPlan, ItemPlan,
    PagePlan, PageSizeBinding, PlanParts, PlanPurpose, PlanScope, ReviewEvidence, ReviewProvenance,
    RuntimeProtocol, TokenBinding, TokenPlacement, TokenType,
};
use super::{RuntimeCatalogError, list_value, map, metadata, services::Services};
use crate::{
    inventory::Kind,
    record::{Exclusions, FieldId, ValueRef},
};
#[cfg(test)]
use bindings::binding;
use bindings::bindings;
use bounds::{optional_u32, positive_u32};
pub(super) fn read<'a>(
    version: i64,
    services: &Services<'a>,
    list: crate::record::ListRef<'_>,
) -> Result<Vec<CallablePlan<'a>>, RuntimeCatalogError> {
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(16));
    let mut plans = if workers > 1 {
        let items = bounded_items(list)?;
        if items.len() >= 64 {
            parallel_plans(version, services, &items, workers)?
        } else {
            let mut cache = IdentityPatternCache::default();
            items
                .iter()
                .map(|value| plan(version, services, value, &mut cache))
                .collect::<Result<Vec<_>, _>>()?
        }
    } else {
        let mut cache = IdentityPatternCache::default();
        metadata::bounded(
            list,
            |value| plan(version, services, value, &mut cache),
            metadata::MAX_ITEMS,
        )?
    };
    dependencies::validate(&mut plans)?;
    skips::validate(&plans)?;
    Ok(plans)
}

fn bounded_items(
    list: crate::record::ListRef<'_>,
) -> Result<Vec<ValueRef<'_>>, RuntimeCatalogError> {
    let mut items = Vec::new();
    for entry in list.try_iter()? {
        if items.len() >= metadata::MAX_ITEMS {
            return Err(RuntimeCatalogError::Bounds);
        }
        items.push(entry?);
    }
    Ok(items)
}

fn parallel_plans<'a>(
    version: i64,
    services: &Services<'a>,
    items: &[ValueRef<'_>],
    workers: usize,
) -> Result<Vec<CallablePlan<'a>>, RuntimeCatalogError> {
    use std::sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };
    let mut slots = Vec::new();
    slots
        .try_reserve_exact(items.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    slots.extend(items.iter().copied().map(|value| (value, OnceLock::new())));
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let run = || {
        let mut cache = IdentityPatternCache::default();
        for _ in 0..slots.len() {
            if failed.load(Ordering::Relaxed) {
                break;
            }
            let Some((value, slot)) = slots.get(next.fetch_add(1, Ordering::Relaxed)) else {
                break;
            };
            let result = slot.get_or_init(|| plan(version, services, value, &mut cache));
            if result.is_err() {
                failed.store(true, Ordering::Relaxed);
                break;
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..workers.min(items.len()) {
            if std::thread::Builder::new()
                .spawn_scoped(scope, run)
                .is_err()
            {
                break;
            }
        }
        run();
    });
    let mut plans = Vec::new();
    plans
        .try_reserve_exact(items.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    let mut first_err = None;
    for (_, slot) in slots {
        match slot.into_inner() {
            Some(Ok(plan)) if first_err.is_none() => plans.push(plan),
            Some(Err(err)) if first_err.is_none() => first_err = Some(err),
        Some(Ok(_)) | Some(Err(_)) | None => {}
        }
    }
    if let Some(err) = first_err {
        return Err(err);
    }
    if plans.len() != items.len() {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(plans)
}

fn plan<'a>(
    version: i64,
    services: &Services<'a>,
    value: &ValueRef<'_>,
    cache: &mut IdentityPatternCache<'a>,
) -> Result<CallablePlan<'a>, RuntimeCatalogError> {
    let fields = metadata::IndexedFields::<27>::new(map(value)?)?;
    quota::fields(version, &fields)?;
    let service_name = fields.text(1)?;
    let operation_name = fields.text(2)?;
    let (service, operation) = services.operation(&service_name, &operation_name)?;
    decode_plan(
        version,
        &fields,
        &service,
        &operation,
        service_name,
        operation_name,
        cache,
    )
}
fn decode_plan<'a>(
    version: i64,
    fields: &metadata::IndexedFields<'_, 27>,
    service: &crate::catalog::Service<'a>,
    operation: &crate::catalog::Operation<'a>,
    service_name: String,
    operation_name: String,
    cache: &mut IdentityPatternCache<'a>,
) -> Result<CallablePlan<'a>, RuntimeCatalogError> {
    let kind = Kind::parse(&fields.text(3)?)?;
    let items = selection::item(version, fields.map_field(5)?)?;
    let tags = tags::read_indexed(fields, service, operation, &items)?;
    let emission = selection::emission(fields)?;
    let effective_emission = match fields.get(25)? {
        None | Some(ValueRef::Int(0)) => emission,
        Some(ValueRef::Int(1)) => super::super::Emission::WorkOnly,
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => return Err(RuntimeCatalogError::Capability),
    };
    let (purpose, identity, exclusions) =
        plan_base(fields, service, operation, &items, effective_emission)?;
    let protocol = protocol(fields.integer(13)?)?;
    let (projection, classification) =
        capabilities::read_indexed(fields, service, operation, &items)?;
    let resources = super::super::types::ResourceEmissions::new(
        super::super::types::ResourceEmissionPlan::primary(
            &super::super::types::PrimaryEmissionInput {
                kind: &kind,
                items: &items,
                identity: &identity,
                tags: tags.as_ref(),
                exclusions: &exclusions,
                projection: projection.as_ref(),
                classification: classification.as_ref(),
            },
        ),
        emissions::additional(version, fields, &service_name, service, operation)?,
    )?;
    protocol_check::validate(service, protocol)?;
    let routing = routing::read_indexed(fields)?;
    let mut endpoint = endpoint(version, fields.map_field(10)?)?;
    if version <= 8 {
        endpoint.adapt_legacy_policy(&routing);
    }

    let parts = PlanParts {
        service_name: service_name.into_boxed_str(),
        operation_name: operation_name.into_boxed_str(),
        quota_group: quota::read(version, fields)?,
        service: *service,
        operation: *operation,
        kind,
        scope: scope(fields.integer(4)?)?,
        items,
        identity,
        tags,
        bindings: bindings(fields.list(7)?)?.into_boxed_slice(),
        skips: skips::read_indexed(fields)?,
        pagination: page(version, fields.map_field(8)?)?,
        exclusions,
        endpoint,
        review: review(fields.map_field(11)?)?,
        purpose,
        protocol,
        facet_precedence: 0,
        routing,
        branches: routing::branches_indexed(fields)?,
        projection,
        classification,
        identity_text: compiled_identity_text(service, operation, &resources, cache)?,
        emission: effective_emission,
        resources,
        row_policy: row_policy::read(fields)?,
        context_projection: selection::projection(fields)?,
        excluded_members: member_exclusions::read(fields, service, operation)?,
    };
    validation::validate(&parts).map(|()| CallablePlan::new(parts))
}

fn plan_base(
    fields: &metadata::IndexedFields<'_, 27>,
    service: &crate::catalog::Service<'_>,
    operation: &crate::catalog::Operation<'_>,
    items: &ItemPlan,
    emission: super::super::Emission,
) -> Result<(PlanPurpose, IdentityPlan, Exclusions), RuntimeCatalogError> {
    let purpose = plan_purpose(fields, service, operation)?;
    let identity = identity_for(fields.map_field(6)?, &purpose, emission)?;
    let exclusions = plan_exclusions(fields, service, operation, items)?;
    Ok((purpose, identity, exclusions))
}

fn plan_purpose(
    fields: &metadata::IndexedFields<'_, 27>,
    service: &crate::catalog::Service<'_>,
    operation: &crate::catalog::Operation<'_>,
) -> Result<PlanPurpose, RuntimeCatalogError> {
    let resolved_fields = fields.map_field(12)?;
    if metadata::integer(resolved_fields, 1)? == 3 {
        Ok(PlanPurpose::TagEndpoint(tag_endpoint::read(
            resolved_fields,
            service,
            operation,
        )?))
    } else {
        purpose(resolved_fields)
    }
}

fn plan_exclusions(
    fields: &metadata::IndexedFields<'_, 27>,
    service: &crate::catalog::Service<'_>,
    operation: &crate::catalog::Operation<'_>,
    items: &ItemPlan,
) -> Result<Exclusions, RuntimeCatalogError> {
    let exclusions_list = fields.list(9)?;
    validation::exclusions(service, operation, items, exclusions_list)?;
    map_exclusions::read(
        fields.map(),
        service,
        operation,
        items,
        exclusions(exclusions_list)?,
    )
}

type CompiledIdentityText<'a> = Box<[(Box<str>, super::super::types::IdentityTextPlan<'a>)]>;

fn compiled_identity_text<'a>(
    service: &crate::catalog::Service<'a>,
    operation: &crate::catalog::Operation<'a>,
    resources: &super::super::types::ResourceEmissions,
    cache: &mut IdentityPatternCache<'a>,
) -> Result<CompiledIdentityText<'a>, RuntimeCatalogError> {
    resources
        .iter()
        .map(|emission| {
            Ok((
                Box::from(emission.key()),
                identity_text::compile(
                    service,
                    operation,
                    emission.items(),
                    emission.identity(),
                    cache,
                )?,
            ))
        })
        .collect()
}

fn identity_for(
    fields: crate::record::MapRef<'_>,
    purpose: &PlanPurpose,
    emission: super::super::Emission,
) -> Result<IdentityPlan, RuntimeCatalogError> {
    if matches!(
        purpose,
        PlanPurpose::TagEndpoint(_) | PlanPurpose::EndpointDiscovery
    ) || emission == super::super::Emission::DiscoveryOnly
    {
        let resolved_fields = metadata::IndexedFields::<2>::new(fields)?;
        resolved_fields.only_fields(&[1, 2])?;
        if resolved_fields.integer(1)? != 2 || resolved_fields.list(2)?.count()? != 0 {
            return Err(RuntimeCatalogError::Capability);
        }
        return Ok(IdentityPlan::Key(Box::new([])));
    }
    selection::identity(fields)
}

fn scope(value: i64) -> Result<PlanScope, RuntimeCatalogError> {
    metadata::choose(
        value,
        &[
            (0, PlanScope::Region),
            (1, PlanScope::Account),
            (2, PlanScope::HomeRegion),
        ],
    )
}

fn item_plan(
    version: i64,
    map_value: crate::record::MapRef<'_>,
) -> Result<ItemPlan, RuntimeCatalogError> {
    let resolved_map_value = metadata::IndexedFields::<4>::new(map_value)?;
    let tag = resolved_map_value.integer(1)?;
    resolved_map_value.only_fields(&[1, 2, 3, 4])?;
    let path_absent = resolved_map_value.get(2)?.is_none();
    let item_absent = resolved_map_value.get(3)?.is_none();
    let owner_absent = resolved_map_value.get(4)?.is_none();
    match tag {
        0 if path_absent && item_absent && owner_absent => Ok(ItemPlan::Root),
        1 if item_absent && owner_absent => {
            resolved_map_value.only_fields(&[1, 2])?;
            Ok(ItemPlan::Path(metadata::id_path(
                resolved_map_value.list(2)?,
            )?))
        }
        8 if version >= 6 => {
            resolved_map_value.only_fields(&[1, 2, 3, 4])?;
            Ok(ItemPlan::Nested {
                parents: metadata::id_path(resolved_map_value.list(2)?)?,
                items: FieldId::new(positive_u32(resolved_map_value.integer(3)?)?)?,
                owner: FieldId::new(positive_u32(resolved_map_value.integer(4)?)?)?,
            })
        }
        0 => {
            resolved_map_value.only_fields(&[1])?;
            Ok(ItemPlan::Root)
        }
        1.. => Err(RuntimeCatalogError::Capability),
    }
}

fn identity(map_value: crate::record::MapRef<'_>) -> Result<IdentityPlan, RuntimeCatalogError> {
    let identity_type = metadata::integer(map_value, 1)?;
    metadata::only_fields(map_value, &[1, 2])?;
    match identity_type {
        0 => Ok(IdentityPlan::Arn(metadata::selected_path(metadata::list(
            map_value, 2,
        )?)?)),
        1 => {
            let parts = metadata::bounded(
                metadata::list(map_value, 2)?,
                |entry| identity_part(entry),
                64,
            )?;
            if parts.is_empty() {
                return Err(RuntimeCatalogError::Capability);
            }
            Ok(IdentityPlan::Template(parts.into_boxed_slice()))
        }
        2 => {
            let paths = metadata::bounded(
                metadata::list(map_value, 2)?,
                |entry| metadata::selected_path(list_value(entry)?),
                8,
            )?;
            if paths.is_empty() {
                return Err(RuntimeCatalogError::Capability);
            }
            Ok(IdentityPlan::Key(paths.into_boxed_slice()))
        }
        3.. => Err(RuntimeCatalogError::Capability),
    }
}

fn identity_part<'a>(
    value_input: impl std::borrow::Borrow<ValueRef<'a>>,
) -> Result<IdentityPart, RuntimeCatalogError> {
    let value = value_input.borrow();
    let fields = map(value)?;
    let kind = metadata::integer(fields, 1)?;
    match kind {
        0 => {
            metadata::only_fields(fields, &[1, 2])?;
            Ok(IdentityPart::Literal(metadata::text(fields, 2)?))
        }
        1 => {
            metadata::only_fields(fields, &[1, 2])?;
            Ok(IdentityPart::Field(metadata::selected_path(
                metadata::list(fields, 2)?,
            )?))
        }
        2..=4 => {
            metadata::only_fields(fields, &[1])?;
            match kind {
                2 => Ok(IdentityPart::Partition),
                3 => Ok(IdentityPart::Account),
        4.. => Ok(IdentityPart::Region),
            }
        }
        4.. => Err(RuntimeCatalogError::Capability),
    }
}

fn binding_value(value: &ValueRef<'_>) -> Result<BindingValue, RuntimeCatalogError> {
    fixed_input::decode(value)
}

fn exclusions(list: crate::record::ListRef<'_>) -> Result<Exclusions, RuntimeCatalogError> {
    let paths = metadata::bounded(
        list,
        |value| metadata::id_path(list_value(value)?).map(Vec::from),
        4096,
    )?;
    Ok(Exclusions::new(paths)?)
}
