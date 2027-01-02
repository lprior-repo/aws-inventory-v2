use super::super::RuntimeCatalogError;
use crate::record::ValueRef;

pub(super) fn optional_u32(
    map_value: crate::record::MapRef<'_>,
    key: u32,
) -> Result<Option<u32>, RuntimeCatalogError> {
    match map_value.get_field(crate::record::FieldId::new(key)?)? {
        Some(ValueRef::Int(value)) => Ok(Some(positive_u32(value)?)),
        Some(ValueRef::Null) | None => Ok(None),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn positive_u32(value: i64) -> Result<u32, RuntimeCatalogError> {
    let number = u32::try_from(value).map_err(|_| RuntimeCatalogError::Capability)?;
    if number == 0 {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(number)
}
