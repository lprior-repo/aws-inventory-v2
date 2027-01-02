use super::super::{Service, Shape, validate_shapes};
use crate::{
    catalog::{CatalogError, CatalogKey, list},
    record::{MapRef, ValueRef},
};

impl<'a> Service<'a> {
    pub(in crate::catalog) fn open_scanned(
        bytes: &'a [u8],
        field_names: &'a [u8],
        field_offsets: &'a [u8],
    ) -> Result<Self, CatalogError> {
        let map = MapRef::from_bytes_bounded(bytes)?;
        let shapes = list(map, CatalogKey::Shapes)?;
        let offsets = match map.get_field(CatalogKey::ShapeOffsets.field()?)? {
            Some(ValueRef::Bytes(bytes_bytes)) => bytes_bytes,
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => return Err(CatalogError::Field(CatalogKey::ShapeOffsets)),
        };
        let (shape_count, shapes_bytes) = validate_shapes(
            shapes,
            shapes.encoded_storage(),
            offsets,
            &(field_names, field_offsets),
            |item_map, count, names, item_offsets| {
                Shape::validate_scanned(Shape::new(item_map, count, names, item_offsets)?)
            },
        )?;
        let service = Self {
            map,
            shape_count,
            shapes_bytes,
            shape_offsets: offsets,
            field_names,
            field_offsets,
        };
        service.validate_scanned()?;
        Ok(service)
    }
}
