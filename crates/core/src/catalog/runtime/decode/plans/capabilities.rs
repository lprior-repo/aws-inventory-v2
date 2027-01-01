use super::metadata::IndexedFields;
use super::{RuntimeCatalogError, metadata, tags};
use crate::{
    catalog::runtime::{ItemPlan, KindClassificationPlan, ResourceProjectionPlan},
    catalog::{Operation, Service},
    inventory::Kind,
    record::{FieldId, MapRef, ValueRef},
};

pub(super) fn read(
    fields: MapRef<'_>,
    service: &Service<'_>,
    operation: &Operation<'_>,
    items: &ItemPlan,
) -> Result<
    (
        Option<ResourceProjectionPlan>,
        Option<KindClassificationPlan>,
    ),
    RuntimeCatalogError,
> {
    read_values(
        fields.get_field(FieldId::new(17)?)?.as_ref(),
        fields.get_field(FieldId::new(18)?)?.as_ref(),
        service,
        operation,
        items,
    )
}

pub(super) fn read_indexed(
    fields: &IndexedFields<'_, 27>,
    service: &Service<'_>,
    operation: &Operation<'_>,
    items: &ItemPlan,
) -> Result<
    (
        Option<ResourceProjectionPlan>,
        Option<KindClassificationPlan>,
    ),
    RuntimeCatalogError,
> {
    read_values(
        fields.get(17)?.as_ref(),
        fields.get(18)?.as_ref(),
        service,
        operation,
        items,
    )
}

fn read_values(
    projection_value: Option<&ValueRef<'_>>,
    classification_value: Option<&ValueRef<'_>>,
    service: &Service<'_>,
    operation: &Operation<'_>,
    items: &ItemPlan,
) -> Result<
    (
        Option<ResourceProjectionPlan>,
        Option<KindClassificationPlan>,
    ),
    RuntimeCatalogError,
> {
    let item = tags::selected_item(service, operation, items)?;
    let projection = projection_value
        .map(|value| {
            let fields = super::super::map(*value)?;
            let path = metadata::id_path(metadata::list(fields, 2)?)?;
            match metadata::integer(fields, 1)? {
                0 | 1 => {
                    metadata::only_fields(fields, &[1, 2])?;
                    string_path(service, item, &path)?;
                    if metadata::integer(fields, 1)? == 0 {
                        Ok(ResourceProjectionPlan::IamTrustSummary { path })
                    } else {
                        Ok(ResourceProjectionPlan::SensitiveDigest { path })
                    }
                }
                2 => {
                    metadata::only_fields(fields, &[1, 2, 3])?;
                    let target = tags::resolve(service, item, &path)?;
                    let shape = tags::shape(service, target)?;
                    if shape.kind()? != "map" {
                        return Err(RuntimeCatalogError::Capability);
                    }
                    let resolved_value =
                        shape.map_value()?.ok_or(RuntimeCatalogError::Capability)?;
                    if !super::validation::text_kind(tags::target_kind(service, resolved_value)?) {
                        return Err(RuntimeCatalogError::Capability);
                    }
                    let key = metadata::text(fields, 3)?;
                    if key.is_empty() || key.len() > 256 {
                        return Err(RuntimeCatalogError::Capability);
                    }
                    Ok(ResourceProjectionPlan::SensitiveMapDigest { path, key })
                }
                _ => Err(RuntimeCatalogError::Capability),
            }
        })
        .transpose()?;
    let classification = classification_value
        .map(|value| {
            let fields = super::super::map(*value)?;
            metadata::only_fields(fields, &[1, 2])?;
            let path = metadata::id_path(metadata::list(fields, 1)?)?;
            string_path(service, item, &path)?;
            let variants = metadata::bounded(metadata::list(fields, 2)?, variant, 64)?;
            if variants.is_empty()
                || variants.iter().enumerate().any(|(index, (item_value, _))| {
                    variants
                        .iter()
                        .take(index)
                        .any(|(previous, _)| previous == item_value)
                })
            {
                return Err(RuntimeCatalogError::Capability);
            }
            Ok(KindClassificationPlan {
                path,
                variants: variants.into_boxed_slice(),
            })
        })
        .transpose()?;
    Ok((projection, classification))
}

fn string_path(
    service: &Service<'_>,
    item: crate::catalog::Target,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    if !super::validation::text_kind(tags::target_kind(
        service,
        tags::resolve(service, item, path)?,
    )?) {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}
fn variant(value: &ValueRef<'_>) -> Result<(String, Kind), RuntimeCatalogError> {
    let fields = super::super::map(*value)?;
    metadata::only_fields(fields, &[1, 2])?;
    let resolved_value = metadata::text(fields, 1)?;
    if resolved_value.is_empty() || resolved_value.len() > 256 || !resolved_value.is_ascii() {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok((resolved_value, Kind::parse(&metadata::text(fields, 2)?)?))
}
