use super::{Shape, Target, enum_values, error, member_id, target, value_constraints};
use crate::{
    catalog::{
        CatalogError, CatalogKey, SHAPE_KINDS, number,
        views::{fields::Fields, wire},
    },
    record::{FieldId, MapRef, ValueRef},
};

pub(super) fn validate(shape: Shape<'_>) -> Result<(), CatalogError> {
    let fields = Fields::new(shape.map)?;
    fields.text(CatalogKey::Name)?;
    let code =
        usize::try_from(fields.integer(CatalogKey::Kind)?).map_err(|_| CatalogError::Reference)?;
    let kind = SHAPE_KINDS
        .get(code)
        .copied()
        .ok_or(CatalogError::Reference)?;
    fields.optional_text(CatalogKey::Arn)?;
    error::read_fields(|key| fields.get(key))?;
    fields.optional_text(CatalogKey::References)?;
    fields.optional_text(CatalogKey::ArnReference)?;
    text_list(&fields, CatalogKey::ResourceOperations)?;
    text_list(&fields, CatalogKey::ResourceIdentifiers)?;
    wire::validation::shape(&fields)?;
    enum_values::validate_value(fields.get(CatalogKey::EnumValues)?, kind)?;
    value_constraints::validate_value(fields.get(CatalogKey::ValueConstraints)?)?;
    for key in [
        CatalogKey::ElementWire,
        CatalogKey::MapKeyWire,
        CatalogKey::MapValueWire,
    ] {
        if let Some(map) = fields.optional_map(key)? {
            value_constraints::validate(map)?;
        }
    }
    members(&shape, &fields, kind)?;
    relations(&fields, shape.count, kind)
}

fn text_list(fields: &Fields<'_>, key: CatalogKey) -> Result<(), CatalogError> {
    if let Some(values) = fields.optional_list(key)? {
        values
            .try_iter()?
            .try_for_each(|value| value?.as_text().map(|_| ()).ok_or(CatalogError::Field(key)))?;
    }
    Ok(())
}

fn members(shape: &Shape<'_>, fields: &Fields<'_>, kind: &str) -> Result<(), CatalogError> {
    let Some(members) = fields.optional_list(CatalogKey::Members)? else {
        return Ok(());
    };
    members.try_iter()?.try_fold(None, |previous, value| {
        let ValueRef::Map(map) = value? else {
            return Err(CatalogError::Reference);
        };
        member(shape, map, kind, previous).map(Some)
    })?;
    Ok(())
}

fn member(
    shape: &Shape<'_>,
    map: MapRef<'_>,
    kind: &str,
    previous: Option<FieldId>,
) -> Result<FieldId, CatalogError> {
    let fields = Fields::new(map)?;
    let id = member_id(
        &fields
            .get(CatalogKey::MemberId)?
            .ok_or(CatalogError::Reference)?,
    )?;
    let raw = number(
        &fields
            .get(CatalogKey::MemberTarget)?
            .ok_or(CatalogError::Reference)?,
    )?;
    target(raw, shape.count)?;
    if !matches!(
        fields.get(CatalogKey::MemberRequired)?,
        Some(ValueRef::Bool(_))
    ) {
        return Err(CatalogError::Reference);
    }
    if previous.is_some_and(|item_previous| item_previous >= id) {
        return Err(CatalogError::Reference);
    }
    super::super::field_name(shape.field_names, shape.field_offsets, id)?;
    wire::validation::member(&fields)?;
    fields.optional_text(CatalogKey::ArnReference)?;
    fields.optional_text(CatalogKey::References)?;
    value_constraints::validate_value(fields.get(CatalogKey::ValueConstraints)?)?;
    if !matches!(kind, "structure" | "union") {
        return Err(CatalogError::Field(CatalogKey::Members));
    }
    Ok(id)
}

fn relations(fields: &Fields<'_>, count: usize, kind: &str) -> Result<(), CatalogError> {
    let element = reference(fields, CatalogKey::Element, count)?;
    let key = reference(fields, CatalogKey::MapKey, count)?;
    let value = reference(fields, CatalogKey::MapValue, count)?;
    wire::validation::nested(fields, CatalogKey::ElementWire)?;
    wire::validation::nested(fields, CatalogKey::MapKeyWire)?;
    wire::validation::nested(fields, CatalogKey::MapValueWire)?;
    if element.is_some() != (kind == "list")
        || key.is_some() != (kind == "map")
        || value.is_some() != (kind == "map")
    {
        return Err(CatalogError::Reference);
    }
    Ok(())
}

fn reference(
    fields: &Fields<'_>,
    key: CatalogKey,
    count: usize,
) -> Result<Option<Target>, CatalogError> {
    match fields.get(key)? {
        Some(ValueRef::Int(raw)) => target(raw, count).map(Some),
        None => Ok(None),
        Some(
            ValueRef::Null
            | ValueRef::Bool(_)
            | ValueRef::Float(_)
            | ValueRef::Text(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_)
            | ValueRef::List(_)
            | ValueRef::Map(_),
        ) => Err(CatalogError::Field(key)),
    }
}
