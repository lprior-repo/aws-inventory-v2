#[cfg(inventory_verus)]
use vstd::prelude::*;

pub(super) const MAX_SOURCE_FIELDS: usize = 64;
pub(super) const MAX_UNKNOWN_FIELDS: usize = 64;
pub(super) const MAX_MAPPING_FIELDS: usize = 16;
pub(super) const MAX_PAGES: usize = 17;
pub(super) const MAPPING_VERSION: u16 = 1;
pub(super) const MAX_PROJECTED_STRING_BYTES: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldState {
    Absent,
    Present,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionStatus {
    Projected,
    Partial,
    UnknownKind,
    UnsupportedKind,
    UnsupportedMappingVersion,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProjectedValue<'a> {
    Text(&'a str),
    Integer(i64),
    Boolean(bool),
    Timestamp(i64, u32),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(present: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FieldDecision {
    #[cfg_attr(flux, flux::field(bool[present]))]
    pub present: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(present: bool) -> FieldDecision{v: v.present == present}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.present == present))]
pub(super) fn field_decision(present: bool) -> FieldDecision {
    FieldDecision { present }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(present: bool, has_value: bool) -> bool[present == has_value]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (present == has_value)))]
pub(super) fn presence_matches_value(present: bool, has_value: bool) -> bool {
    present == has_value
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(value_present: bool, is_zero: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NumericDecision {
    #[cfg_attr(flux, flux::field(bool[value_present]))]
    pub value_present: bool,
    #[cfg_attr(flux, flux::field(bool[is_zero]))]
    pub is_zero: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(value_present: bool, is_zero: bool) -> NumericDecision{v: v.value_present == value_present && v.is_zero == is_zero}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.value_present == value_present && result.is_zero == is_zero))]
pub(super) fn numeric_decision(value_present: bool, is_zero: bool) -> NumericDecision {
    NumericDecision {
        value_present,
        is_zero,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(field_count: usize, max_fields: usize) -> bool[field_count <= max_fields]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (field_count <= max_fields)))]
pub(super) fn source_fields_within_limit(field_count: usize, max_fields: usize) -> bool {
    field_count <= max_fields
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_matches: bool, source_present: bool) -> bool[source_matches && source_present]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (source_matches && source_present)))]
pub(super) fn should_project_source(source_matches: bool, source_present: bool) -> bool {
    source_matches && source_present
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_matches: bool) -> bool[!source_matches]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == !source_matches))]
pub(super) fn source_is_additive(source_matches: bool) -> bool {
    !source_matches
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(catalog_known: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct UnmappedSourceDecision {
    #[cfg_attr(flux, flux::field(bool[catalog_known]))]
    pub catalog_known: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(catalog_known: bool) -> UnmappedSourceDecision{v: v.catalog_known == catalog_known}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.catalog_known == catalog_known))]
pub(super) fn unmapped_source_decision(catalog_known: bool) -> UnmappedSourceDecision {
    UnmappedSourceDecision { catalog_known }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(matches_schema: bool, source_present: bool, projected: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SourceResolution {
    #[cfg_attr(flux, flux::field(bool[matches_schema]))]
    pub matches_schema: bool,
    #[cfg_attr(flux, flux::field(bool[source_present]))]
    pub source_present: bool,
    #[cfg_attr(flux, flux::field(bool[projected]))]
    pub projected: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(matches_schema: bool, source_present: bool) -> SourceResolution{v: v.matches_schema == matches_schema && v.source_present == source_present && v.projected == (matches_schema && source_present)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.matches_schema == matches_schema && result.source_present == source_present && result.projected == (matches_schema && source_present)))]
pub(super) fn source_resolution(matches_schema: bool, source_present: bool) -> SourceResolution {
    SourceResolution {
        matches_schema,
        source_present,
        projected: should_project_source(matches_schema, source_present),
    }
}
