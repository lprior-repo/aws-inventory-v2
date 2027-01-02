use crate::{
    catalog::{CatalogError, CatalogKey},
    record::{KeyRef, ListRef, MapRef, ValueRef},
};

const FIELD_SLOTS: usize = 101;

pub(super) struct Fields<'a> {
    map: MapRef<'a>,
    positions: [u32; FIELD_SLOTS],
}

impl<'a> Fields<'a> {
    pub(super) fn from_bounded_bytes(bytes: &'a [u8]) -> Result<(MapRef<'a>, Self), CatalogError> {
        let (map, positions) = MapRef::from_bytes_bounded_positions::<FIELD_SLOTS>(bytes)?;
        Ok((map, Self { map, positions }))
    }

    pub(super) fn new(map: MapRef<'a>) -> Result<Self, CatalogError> {
        let mut positions = [0; FIELD_SLOTS];
        for entry in map.field_positions()? {
            let (key, position) = entry?;
            let KeyRef::Field(id) = key else {
                continue;
            };
            if let Ok(index) = usize::try_from(id.value())
                && let Some(slot) = positions.get_mut(index)
            {
                *slot = u32::try_from(position).map_err(|_| CatalogError::Overflow)?;
            }
        }
        Ok(Self { map, positions })
    }

    pub(super) fn get(&self, key: CatalogKey) -> Result<Option<ValueRef<'a>>, CatalogError> {
        let index = usize::try_from(key.field()?.value()).map_err(|_| CatalogError::Overflow)?;
        let position = self
            .positions
            .get(index)
            .copied()
            .ok_or(CatalogError::Field(key))?;
        if position == 0 {
            return Ok(None);
        }
        let converted_position = usize::try_from(position).map_err(|_| CatalogError::Overflow)?;
        self.map
            .indexed_value(converted_position)
            .map(Some)
            .map_err(Into::into)
    }

    pub(super) fn lacks_all(&self, keys: &[CatalogKey]) -> bool {
        keys.iter().all(|key| {
            let Ok(field) = key.field() else {
                return false;
            };
            let Ok(index) = usize::try_from(field.value()) else {
                return false;
            };
            self.positions.get(index) == Some(&0)
        })
    }

    pub(super) fn required(&self, key: CatalogKey) -> Result<ValueRef<'a>, CatalogError> {
        self.get(key)?.ok_or(CatalogError::Field(key))
    }

    pub(super) fn text(&self, key: CatalogKey) -> Result<&'a str, CatalogError> {
        self.required(key)?
            .as_text()
            .ok_or(CatalogError::Field(key))
    }

    pub(super) fn optional_text(&self, key: CatalogKey) -> Result<Option<&'a str>, CatalogError> {
        match self.get(key)? {
            None => Ok(None),
            Some(ValueRef::Text(value)) => Ok(Some(value)),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn integer(&self, key: CatalogKey) -> Result<i64, CatalogError> {
        self.required(key)?.as_int().ok_or(CatalogError::Field(key))
    }

    pub(super) fn flag(&self, key: CatalogKey) -> Result<bool, CatalogError> {
        match self.get(key)? {
            None => Ok(false),
            Some(ValueRef::Bool(value)) => Ok(value),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn list(&self, key: CatalogKey) -> Result<ListRef<'a>, CatalogError> {
        self.required(key)?
            .as_list()
            .ok_or(CatalogError::Field(key))
    }

    pub(super) fn raw_list(&self, key: CatalogKey) -> Result<ListRef<'a>, CatalogError> {
        let index = usize::try_from(key.field()?.value()).map_err(|_| CatalogError::Overflow)?;
        let position = self
            .positions
            .get(index)
            .copied()
            .ok_or(CatalogError::Field(key))?;
        if position == 0 {
            return Err(CatalogError::Field(key));
        }
        let converted_position = usize::try_from(position).map_err(|_| CatalogError::Overflow)?;
        self.map
            .indexed_raw_list(converted_position)?
            .ok_or(CatalogError::Field(key))
    }

    pub(super) fn optional_list(
        &self,
        key: CatalogKey,
    ) -> Result<Option<ListRef<'a>>, CatalogError> {
        match self.get(key)? {
            None => Ok(None),
            Some(ValueRef::List(value)) => Ok(Some(value)),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn optional_map(&self, key: CatalogKey) -> Result<Option<MapRef<'a>>, CatalogError> {
        match self.get(key)? {
            None => Ok(None),
            Some(ValueRef::Map(value)) => Ok(Some(value)),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn bytes(&self, key: CatalogKey) -> Result<&'a [u8], CatalogError> {
        self.required(key)?
            .as_bytes()
            .ok_or(CatalogError::Field(key))
    }
}

#[cfg(test)]
mod tests;
