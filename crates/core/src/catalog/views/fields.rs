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
            key.field()
                .ok()
                .and_then(|field| usize::try_from(field.value()).ok())
                .and_then(|index| self.positions.get(index))
                .is_some_and(|position| *position == 0)
        })
    }

    pub(super) fn required(&self, key: CatalogKey) -> Result<ValueRef<'a>, CatalogError> {
        self.get(key)?.ok_or(CatalogError::Field(key))
    }

    pub(super) fn text(&self, key: CatalogKey) -> Result<&'a str, CatalogError> {
        match self.required(key)? {
            ValueRef::Text(value) => Ok(value),
            _ => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn optional_text(&self, key: CatalogKey) -> Result<Option<&'a str>, CatalogError> {
        match self.get(key)? {
            None => Ok(None),
            Some(ValueRef::Text(value)) => Ok(Some(value)),
            _ => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn integer(&self, key: CatalogKey) -> Result<i64, CatalogError> {
        match self.required(key)? {
            ValueRef::Int(value) => Ok(value),
            _ => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn flag(&self, key: CatalogKey) -> Result<bool, CatalogError> {
        match self.get(key)? {
            None => Ok(false),
            Some(ValueRef::Bool(value)) => Ok(value),
            _ => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn list(&self, key: CatalogKey) -> Result<ListRef<'a>, CatalogError> {
        match self.required(key)? {
            ValueRef::List(value) => Ok(value),
            _ => Err(CatalogError::Field(key)),
        }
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
            _ => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn optional_map(&self, key: CatalogKey) -> Result<Option<MapRef<'a>>, CatalogError> {
        match self.get(key)? {
            None => Ok(None),
            Some(ValueRef::Map(value)) => Ok(Some(value)),
            _ => Err(CatalogError::Field(key)),
        }
    }

    pub(super) fn bytes(&self, key: CatalogKey) -> Result<&'a [u8], CatalogError> {
        match self.required(key)? {
            ValueRef::Bytes(value) => Ok(value),
            _ => Err(CatalogError::Field(key)),
        }
    }
}

#[cfg(test)]
mod tests;
