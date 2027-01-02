mod enum_values;
mod error;
mod validation;
mod value_constraints;
use super::super::{CatalogError, CatalogKey, SHAPE_KINDS, integer, number, text};
use super::{
    TimestampFormat, XmlNamespace,
    fields::Fields,
    optional_list,
    wire::{self, WireTraits},
};
use crate::record::{FieldId, MapRef, ValueRef};
pub use error::{ErrorKind, ModeledError};
pub use value_constraints::ValueConstraints;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Target {
    Shape(usize),

    Prelude(&'static str),
}
pub(super) fn target(raw: i64, count: usize) -> Result<Target, CatalogError> {
    if raw < -14 {
        return Err(CatalogError::Reference);
    }
    if raw >= 0 {
        let index = usize::try_from(raw).map_err(|_| CatalogError::Reference)?;
        if index >= count {
            return Err(CatalogError::Reference);
        }
        return Ok(Target::Shape(index));
    }
    let ordinal = (-1_i64).checked_sub(raw).ok_or(CatalogError::Reference)?;
    let code = usize::try_from(ordinal).map_err(|_| CatalogError::Reference)?;
    SHAPE_KINDS
        .get(code)
        .map(|kind| Target::Prelude(kind))
        .ok_or(CatalogError::Reference)
}

#[derive(Clone, Copy, Debug)]
pub struct Shape<'a> {
    map: MapRef<'a>,
    count: usize,
    field_names: &'a [u8],
    field_offsets: &'a [u8],
}

pub struct ShapeWire<'a> {
    pub xml_name: Option<&'a str>,
    pub xml_namespace: Option<XmlNamespace<'a>>,
    pub timestamp_format: Option<TimestampFormat>,
    pub media_type: Option<&'a str>,
    pub streaming: bool,
    pub error: Option<ModeledError<'a>>,
}

impl<'a> Shape<'a> {
    pub(super) fn validate_raw(
        map: MapRef<'a>,
        count: usize,
        field_names: &'a [u8],
        field_offsets: &'a [u8],
    ) -> Result<(), CatalogError> {
        validation::validate(Self {
            map,
            count,
            field_names,
            field_offsets,
        })
    }

    pub(super) fn new(
        map: MapRef<'a>,
        count: usize,
        field_names: &'a [u8],
        field_offsets: &'a [u8],
    ) -> Result<Self, CatalogError> {
        let shape = Self {
            map,
            count,
            field_names,
            field_offsets,
        };
        shape.name()?;
        shape.kind()?;
        Ok(shape)
    }

    pub fn name(self) -> Result<&'a str, CatalogError> {
        text(self.map, CatalogKey::Name)
    }

    pub fn kind(self) -> Result<&'static str, CatalogError> {
        let code = usize::try_from(integer(self.map, CatalogKey::Kind)?)
            .map_err(|_| CatalogError::Reference)?;
        SHAPE_KINDS
            .get(code)
            .copied()
            .ok_or(CatalogError::Reference)
    }
    pub fn accepts_enum_value(self, value: ValueRef<'_>) -> Result<bool, CatalogError> {
        enum_values::accepts(self.map, self.kind()?, value)
    }
    pub fn first_enum_value(self) -> Result<Option<ValueRef<'a>>, CatalogError> {
        enum_values::first(self.map, self.kind()?)
    }
    pub fn value_constraints(self) -> Result<ValueConstraints<'a>, CatalogError> {
        value_constraints::read(self.map)
    }
    pub fn element_constraints(self) -> Result<ValueConstraints<'a>, CatalogError> {
        value_constraints::nested(self.map, CatalogKey::ElementWire)
    }
    pub fn map_key_constraints(self) -> Result<ValueConstraints<'a>, CatalogError> {
        value_constraints::nested(self.map, CatalogKey::MapKeyWire)
    }
    pub fn map_value_constraints(self) -> Result<ValueConstraints<'a>, CatalogError> {
        value_constraints::nested(self.map, CatalogKey::MapValueWire)
    }
    pub fn error(self) -> Result<Option<ModeledError<'a>>, CatalogError> {
        error::read(self.map)
    }
    pub const fn wire(self) -> Result<WireTraits<'a>, CatalogError> {
        Ok(WireTraits::shape(self.map))
    }
    pub fn wire_metadata(self) -> Result<ShapeWire<'a>, CatalogError> {
        let fields = Fields::new(self.map)?;
        let xml_namespace = match fields.optional_text(CatalogKey::ShapeXmlNamespace)? {
            Some(uri) => Some(XmlNamespace {
                uri,
                prefix: fields.optional_text(CatalogKey::ShapeXmlPrefix)?,
            }),
            None => None,
        };
        let timestamp = CatalogKey::ShapeTimestampFormat;
        Ok(ShapeWire {
            xml_name: fields.optional_text(CatalogKey::ShapeXmlName)?,
            xml_namespace,
            timestamp_format: wire::timestamp(fields.get(timestamp)?, timestamp)?,
            media_type: fields.optional_text(CatalogKey::MediaType)?,
            streaming: fields.flag(CatalogKey::Streaming)?,
            error: error::read_fields(|key| fields.get(key))?,
        })
    }
    pub fn element_wire(self) -> Result<WireTraits<'a>, CatalogError> {
        WireTraits::nested(self.map, CatalogKey::ElementWire)
    }
    pub fn map_key_wire(self) -> Result<WireTraits<'a>, CatalogError> {
        WireTraits::nested(self.map, CatalogKey::MapKeyWire)
    }
    pub fn map_value_wire(self) -> Result<WireTraits<'a>, CatalogError> {
        WireTraits::nested(self.map, CatalogKey::MapValueWire)
    }

    pub fn members(
        self,
    ) -> Result<impl Iterator<Item = Result<Member<'a>, CatalogError>> + 'a, CatalogError> {
        let members = optional_list(self.map, CatalogKey::Members)?;
        let mut previous = None;
        Ok(members.into_iter().flatten().map(move |value| {
            let member = read_member(&value?, self.count, self.field_names, self.field_offsets)?;
            if previous.is_some_and(|id| id >= member.id) {
                return Err(CatalogError::Reference);
            }
            previous = Some(member.id);
            Ok(member)
        }))
    }

    pub fn element(self) -> Result<Option<Target>, CatalogError> {
        self.reference(CatalogKey::Element)
    }

    pub fn map_key(self) -> Result<Option<Target>, CatalogError> {
        self.reference(CatalogKey::MapKey)
    }

    pub fn map_value(self) -> Result<Option<Target>, CatalogError> {
        self.reference(CatalogKey::MapValue)
    }

    pub fn arn(self) -> Result<Option<&'a str>, CatalogError> {
        match self.map.get_field(CatalogKey::Arn.field()?)? {
            None => Ok(None),
            Some(ValueRef::Text(text)) => Ok(Some(text)),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(CatalogError::Field(CatalogKey::Arn)),
        }
    }
    pub fn references(self) -> Result<Option<&'a str>, CatalogError> {
        super::optional_text(self.map, CatalogKey::References)
    }

    pub fn arn_reference(self) -> Result<Option<&'a str>, CatalogError> {
        super::optional_text(self.map, CatalogKey::ArnReference)
    }

    pub fn resource_operations(
        self,
    ) -> Result<impl Iterator<Item = Result<&'a str, CatalogError>>, CatalogError> {
        self.text_list(CatalogKey::ResourceOperations)
    }
    pub fn resource_identifiers(
        self,
    ) -> Result<impl Iterator<Item = Result<&'a str, CatalogError>>, CatalogError> {
        self.text_list(CatalogKey::ResourceIdentifiers)
    }
    fn text_list(
        self,
        key: CatalogKey,
    ) -> Result<impl Iterator<Item = Result<&'a str, CatalogError>>, CatalogError> {
        Ok(optional_list(self.map, key)?
            .into_iter()
            .flatten()
            .map(move |value| value?.as_text().ok_or(CatalogError::Field(key))))
    }
    fn reference(self, key: CatalogKey) -> Result<Option<Target>, CatalogError> {
        match self.map.get_field(key.field()?)? {
            Some(ValueRef::Int(raw)) => target(raw, self.count).map(Some),
            None => Ok(None),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(CatalogError::Field(key)),
        }
    }
    #[cfg(test)]
    pub(super) fn validate_scanned(self) -> Result<(), CatalogError> {
        self.name()?;
        let kind = self.kind()?;
        self.arn()?;
        self.error()?;
        self.references()?;
        self.arn_reference()?;
        self.resource_operations()?
            .try_for_each(|value| value.map(|_| ()))?;
        self.resource_identifiers()?
            .try_for_each(|value| value.map(|_| ()))?;
        self.wire()?.validate()?;
        enum_values::validate(self.map, kind)?;
        value_constraints::validate(self.map)?;
        for key in [
            CatalogKey::ElementWire,
            CatalogKey::MapKeyWire,
            CatalogKey::MapValueWire,
        ] {
            value_constraints::validate_nested(self.map, key)?;
        }
        self.validate_members(kind)?;
        let element = self.element()?;
        let key = self.map_key()?;
        let value = self.map_value()?;
        self.element_wire()?.validate()?;
        self.map_key_wire()?.validate()?;
        self.map_value_wire()?.validate()?;
        if element.is_some() != (kind == "list")
            || key.is_some() != (kind == "map")
            || value.is_some() != (kind == "map")
        {
            return Err(CatalogError::Reference);
        }
        Ok(())
    }
    #[cfg(test)]
    fn validate_members(self, kind: &str) -> Result<(), CatalogError> {
        self.members()?.try_for_each(|member| {
            let resolved_member = member?;
            resolved_member.name()?;
            resolved_member.wire()?.validate()?;
            resolved_member.arn_reference()?;
            resolved_member.references()?;
            value_constraints::validate(resolved_member.map)?;
            if !matches!(kind, "structure" | "union") {
                return Err(CatalogError::Field(CatalogKey::Members));
            }
            Ok(())
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Member<'a> {
    pub id: FieldId,
    pub target: Target,
    pub required: bool,
    map: MapRef<'a>,
    field_names: &'a [u8],
    field_offsets: &'a [u8],
}
impl<'a> Member<'a> {
    pub fn name(self) -> Result<&'a str, CatalogError> {
        super::field_name(self.field_names, self.field_offsets, self.id)
    }
    pub const fn wire(self) -> Result<WireTraits<'a>, CatalogError> {
        Ok(WireTraits::member(self.map))
    }
    pub fn default_value(self) -> Result<Option<ValueRef<'a>>, CatalogError> {
        self.wire()?.default_value()
    }
    pub fn value_constraints(self) -> Result<ValueConstraints<'a>, CatalogError> {
        value_constraints::read(self.map)
    }
    pub fn client_optional(self) -> Result<bool, CatalogError> {
        self.wire()?.client_optional()
    }
    pub fn arn_reference(self) -> Result<Option<&'a str>, CatalogError> {
        super::optional_text(self.map, CatalogKey::ArnReference)
    }

    pub fn references(self) -> Result<Option<&'a str>, CatalogError> {
        super::optional_text(self.map, CatalogKey::References)
    }
}
fn read_member<'a>(
    value: &ValueRef<'a>,
    count: usize,
    field_names: &'a [u8],
    field_offsets: &'a [u8],
) -> Result<Member<'a>, CatalogError> {
    let ValueRef::Map(map) = *value else {
        return Err(CatalogError::Reference);
    };
    let id = member_id(
        &map.get_field(CatalogKey::MemberId.field()?)?
            .ok_or(CatalogError::Reference)?,
    )?;
    let target_value = map.get_field(CatalogKey::MemberTarget.field()?)?;
    let target_raw = number(&target_value.ok_or(CatalogError::Reference)?)?;
    let target = target(target_raw, count)?;
    let required_value = map.get_field(CatalogKey::MemberRequired.field()?)?;
    let Some(ValueRef::Bool(required)) = required_value else {
        return Err(CatalogError::Reference);
    };
    Ok(Member {
        id,
        target,
        required,
        map,
        field_names,
        field_offsets,
    })
}

fn member_id(value: &ValueRef<'_>) -> Result<FieldId, CatalogError> {
    let raw = u32::try_from(number(value)?).map_err(|_| CatalogError::Reference)?;
    Ok(FieldId::new(raw)?)
}
