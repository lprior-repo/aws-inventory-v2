use super::metadata::IndexedFields;
use super::{RuntimeCatalogError, metadata, tags};
use crate::{
    catalog::{Operation, Service, Target},
    record::{FieldId, MemberExclusions, ValueRef},
};

pub(super) fn read(
    fields: &IndexedFields<'_, 27>,
    service: &Service<'_>,
    operation: &Operation<'_>,
) -> Result<MemberExclusions, RuntimeCatalogError> {
    let Some(value) = fields.get(24)? else {
        return Ok(MemberExclusions::default());
    };
    let ValueRef::List(list) = value else {
        return Err(RuntimeCatalogError::Capability);
    };
    let members = metadata::bounded(
        list,
        |item_value| {
            let path = metadata::id_path(super::super::list_value(*item_value)?)?;
            validate(service, operation.output()?, &path)?;
            path.last().copied().ok_or(RuntimeCatalogError::Capability)
        },
        8,
    )?;
    Ok(MemberExclusions::new(members)?)
}

fn validate(
    service: &Service<'_>,
    output: Target,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    path.iter()
        .try_fold(output, |target, field| {
            let resolved_target = aggregate_element(service, target)?;
            Ok(tags::member(&tags::shape(service, resolved_target)?, *field)?.target)
        })
        .map(|_| ())
}

fn aggregate_element(service: &Service<'_>, target: Target) -> Result<Target, RuntimeCatalogError> {
    let inner_target = (0..8).try_fold(target, |inner_target_2, _| {
        match tags::target_kind(service, inner_target_2)? {
            "list" => tags::shape(service, inner_target_2)?
                .element()?
                .ok_or(RuntimeCatalogError::Capability),
            "map" => Err(RuntimeCatalogError::Capability),
            _ => Ok(inner_target_2),
        }
    })?;
    if tags::target_kind(service, inner_target)? == "list" {
        return Err(RuntimeCatalogError::Bounds);
    }
    Ok(inner_target)
}
