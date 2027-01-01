use super::{CatalogError, CatalogKey, ValueRef, WireRole, WireTraits};

pub(super) fn default_value(wire: WireTraits<'_>) -> Result<Option<ValueRef<'_>>, CatalogError> {
    let Some(map) = wire.map.filter(|_| matches!(wire.role, WireRole::Member)) else {
        return Ok(None);
    };
    Ok(map.get_field(CatalogKey::DefaultValue.field()?)?)
}

pub(super) fn client_optional(wire: WireTraits<'_>) -> Result<bool, CatalogError> {
    match wire.role {
        WireRole::Member => wire.flag(CatalogKey::ClientOptional),
        WireRole::Empty | WireRole::Shape | WireRole::Service => Ok(false),
    }
}
