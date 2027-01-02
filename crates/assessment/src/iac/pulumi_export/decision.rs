use super::{DecodeError, PulumiError};
use serde_json::Value;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(source: &str) -> &str))]
#[cfg_attr(inventory_verus, verus_spec(key => ensures
    key == source,
))]
pub(crate) fn source_urn_key(source: &str) -> &str {
    source
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match decoded {
        Ok(value) => Ok(value),
        Err(DecodeError::Malformed) => Err(PulumiError::MalformedExport),
        Err(DecodeError::DuplicateField) => Err(PulumiError::DuplicateField),
        Err(DecodeError::InputLimitExceeded) => Err(PulumiError::ExportTooComplex),
    },
))]
pub(crate) fn pulumi_decode_result(
    decoded: Result<Value, DecodeError>,
) -> Result<Value, PulumiError> {
    match decoded {
        Ok(value) => Ok(value),
        Err(DecodeError::Malformed) => Err(PulumiError::MalformedExport),
        Err(DecodeError::DuplicateField) => Err(PulumiError::DuplicateField),
        Err(DecodeError::InputLimitExceeded) => Err(PulumiError::ExportTooComplex),
    }
}

#[cfg_attr(flux, flux::sig(fn(version: i64) -> bool[version == 3 || version == 4]))]
#[cfg_attr(inventory_verus, verus_spec(supported => ensures
    supported == (version == 3 || version == 4),
))]
pub(crate) fn version_supported(version: i64) -> bool {
    version == 3 || version == 4
}

#[cfg_attr(flux, flux::sig(fn(present: bool, is_object: bool, is_null: bool) -> bool[present && (is_object || is_null)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (present && (is_object || is_null)),
))]
pub(crate) fn deployment_admitted(present: bool, is_object: bool, is_null: bool) -> bool {
    present && (is_object || is_null)
}

#[cfg_attr(flux, flux::sig(fn(present: bool, is_object: bool, is_null: bool) -> bool[!present || is_object || is_null]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (!present || is_object || is_null),
))]
pub(crate) fn metadata_admitted(present: bool, is_object: bool, is_null: bool) -> bool {
    !present || is_object || is_null
}

pub(crate) fn feature_supported(feature: &str) -> bool {
    matches!(
        feature,
        "refreshBeforeUpdate"
            | "views"
            | "hooks"
            | "taint"
            | "replaceWith"
            | "snippets-prototype"
            | "extensionParameterization"
            | "byteString"
    )
}

#[cfg_attr(flux, flux::sig(fn(version_ok: bool, deployment_ok: bool, empty_stack: bool, resources_ok: bool) -> bool[version_ok && deployment_ok && (empty_stack || resources_ok)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (version_ok && deployment_ok && (empty_stack || resources_ok)),
))]
pub(crate) fn export_schema_admitted(
    version_ok: bool,
    deployment_ok: bool,
    empty_stack: bool,
    resources_ok: bool,
) -> bool {
    version_ok && deployment_ok && (empty_stack || resources_ok)
}

#[cfg_attr(flux, flux::sig(fn(present: bool, valid: bool) -> bool[present && valid]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (present && valid),
))]
pub(crate) fn manifest_admitted(present: bool, valid: bool) -> bool {
    present && valid
}

#[cfg_attr(flux, flux::sig(fn(resources_is_array: bool, manifest_admitted: bool, resources_omitted: bool) -> bool[resources_is_array || (manifest_admitted && resources_omitted)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (resources_is_array || (manifest_admitted && resources_omitted)),
))]
pub(crate) fn resources_admitted(
    resources_is_array: bool,
    manifest_admitted: bool,
    resources_omitted: bool,
) -> bool {
    resources_is_array || (manifest_admitted && resources_omitted)
}

#[cfg_attr(flux, flux::sig(fn(count: usize) -> bool[count <= 100000]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (count <= 100_000),
))]
pub(crate) fn resource_count_admitted(count: usize) -> bool {
    count <= super::MAX_RESOURCE_COUNT
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int, source: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UrnProjection<'a> {
    #[cfg_attr(flux, flux::variant(UrnProjection[0, 0]))]
    Missing,
    #[cfg_attr(flux, flux::variant((usize, &(&str, usize[@source])) -> UrnProjection[1, source]))]
    Unique(usize, &'a (&'a str, usize)),
    #[cfg_attr(flux, flux::variant((usize, usize) -> UrnProjection[2, 0]))]
    Duplicate(usize, usize),
    #[cfg_attr(flux, flux::variant(UrnProjection[3, 0]))]
    TooMany,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is TooMany) == (keys@.len() > 100_000),
    (result is Missing) ==> keys@.len() <= 100_000
        && forall |i:int| 0 <= i < keys@.len()
            ==> #[trigger] keys@[i].0@ != expected_key@,
    match result {
        UrnProjection::Unique(i, entry) => i < keys@.len()
            && *entry == keys@[i as int]
            && keys@[i as int].0@ == expected_key@
            && forall |j:int| 0 <= j < keys@.len() && j != i as int
                ==> #[trigger] keys@[j].0@ != expected_key@,
        UrnProjection::Duplicate(i, j) => i < j && j < keys@.len()
            && keys@[i as int].0@ == expected_key@
            && keys@[j as int].0@ == expected_key@,
        _ => true,
    },
))]
#[cfg_attr(flux, flux::sig(fn(keys: &[(&str, usize)][@count], expected_key: &str)
    -> UrnProjection{v: if count > 100000 { v.state == 3 } else { v.state != 3 }}
))]
fn urn_projection_unique<'a>(
    keys: &'a [(&'a str, usize)],
    expected_key: &str,
) -> UrnProjection<'a> {
    if !resource_count_admitted(keys.len()) {
        return UrnProjection::TooMany;
    }
    let mut index = 0_usize;
    let mut projected: Option<(usize, &(&str, usize))> = None;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index as int <= keys@.len() <= 100_000,
        match projected {
            None => forall |i:int| 0 <= i < index as int
                ==> #[trigger] keys@[i].0@ != expected_key@,
            Some((found_index, entry)) => found_index < index
                && *entry == keys@[found_index as int]
                && keys@[found_index as int].0@ == expected_key@
                && forall |i:int| 0 <= i < index as int && i != found_index as int
                    ==> #[trigger] keys@[i].0@ != expected_key@,
        },
        decreases keys@.len() - index as int,
    ))]
    while index < keys.len() {
        let Some(entry) = keys.get(index) else {
            return UrnProjection::Missing;
        };
        if entry.0 == expected_key {
            if let Some((first_index, _)) = projected {
                return UrnProjection::Duplicate(first_index, index);
            }
            projected = Some((index, entry));
        }
        index = index.saturating_add(1);
    }
    match projected {
        Some((matched_index, entry)) => UrnProjection::Unique(matched_index, entry),
        None => UrnProjection::Missing,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int, source: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UrnPublication {
    #[cfg_attr(flux, flux::variant(UrnPublication[0, 0]))]
    Missing,
    #[cfg_attr(flux, flux::variant((usize[@source]) -> UrnPublication[1, source]))]
    Unique(usize),
    #[cfg_attr(flux, flux::variant(UrnPublication[2, 0]))]
    Duplicate,
    #[cfg_attr(flux, flux::variant(UrnPublication[3, 0]))]
    TooMany,
}

#[cfg_attr(flux, flux::sig(fn(projection: &UrnProjection[@state, @source]) -> UrnPublication[state, source]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match *projection {
        UrnProjection::Missing => UrnPublication::Missing,
        UrnProjection::Unique(_, entry) => UrnPublication::Unique(entry.1),
        UrnProjection::Duplicate(_, _) => UrnPublication::Duplicate,
        UrnProjection::TooMany => UrnPublication::TooMany,
    },
))]
fn publication_from_projection(projection: &UrnProjection<'_>) -> UrnPublication {
    match projection {
        UrnProjection::Missing => UrnPublication::Missing,
        UrnProjection::Unique(_, entry) => UrnPublication::Unique(entry.1),
        UrnProjection::Duplicate(_, _) => UrnPublication::Duplicate,
        UrnProjection::TooMany => UrnPublication::TooMany,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is TooMany) == (keys@.len() > 100_000),
    (result is Missing) ==> keys@.len() <= 100_000
        && forall |i:int| 0 <= i < keys@.len()
            ==> #[trigger] keys@[i].0@ != expected_key@,
    match result {
        UrnPublication::Unique(source) => exists |i:int| 0 <= i < keys@.len()
            && #[trigger] keys@[i].0@ == expected_key@
            && keys@[i].1 == source
            && forall |j:int| 0 <= j < keys@.len() && j != i
                ==> #[trigger] keys@[j].0@ != expected_key@,
        _ => true,
    },
    (result is Duplicate) ==> keys@.len() <= 100_000
        && exists |i:int, j:int| 0 <= i < j < keys@.len()
            && keys@[i].0@ == expected_key@
            && keys@[j].0@ == expected_key@,
))]
#[cfg_attr(flux, flux::sig(fn(keys: &[(&str, usize)][@count], expected_key: &str)
    -> UrnPublication{v: if count > 100000 { v.state == 3 } else { v.state != 3 }}
))]
pub(crate) fn urn_publication_index(keys: &[(&str, usize)], expected_key: &str) -> UrnPublication {
    let projection = urn_projection_unique(keys, expected_key);
    publication_from_projection(&projection)
}

#[cfg_attr(flux, flux::sig(fn(has_identity: bool, same_identity: bool) -> bool[!has_identity || same_identity]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (!has_identity || same_identity),
))]
pub(crate) fn stack_identity_admitted(has_identity: bool, same_identity: bool) -> bool {
    !has_identity || same_identity
}

#[cfg_attr(flux, flux::sig(fn(nonempty: bool, bounded: bool, clean: bool) -> bool[nonempty && bounded && clean]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (nonempty && bounded && clean),
))]
pub(crate) fn segment_admitted(nonempty: bool, bounded: bool, clean: bool) -> bool {
    nonempty && bounded && clean
}

#[cfg_attr(flux, flux::sig(fn(bounded: bool, clean: bool, has_prefix: bool, segment_count_ok: bool, components_admitted: bool) -> bool[bounded && clean && has_prefix && segment_count_ok && components_admitted]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (bounded && clean && has_prefix && segment_count_ok && components_admitted),
))]
pub(crate) fn urn_admitted(
    bounded: bool,
    clean: bool,
    has_prefix: bool,
    segment_count_ok: bool,
    components_admitted: bool,
) -> bool {
    bounded && clean && has_prefix && segment_count_ok && components_admitted
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(state: int, source: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProviderAdmission {
    #[cfg_attr(flux, flux::variant(ProviderAdmission[0, 0]))]
    Inferred,
    #[cfg_attr(flux, flux::variant((usize[@source]) -> ProviderAdmission[1, source]))]
    Bound(usize),
    #[cfg_attr(flux, flux::variant(ProviderAdmission[2, 0]))]
    Rejected,
}

#[cfg_attr(flux, flux::sig(fn(
    UrnPublication[@state, @source], can_infer_without_row: bool, live_type: bool, id_matches: bool
) -> ProviderAdmission[
    if state == 0 && can_infer_without_row { 0 }
    else if state == 1 && live_type && id_matches { 1 }
    else { 2 },
    if state == 1 && live_type && id_matches { source } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Inferred) == ((lookup is Missing) && can_infer_without_row),
    (result is Bound) == ((lookup is Unique) && live_type && id_matches),
    match result {
        ProviderAdmission::Bound(source) => lookup == UrnPublication::Unique(source),
        _ => true,
    },
    (result is Rejected) == (!((lookup is Missing) && can_infer_without_row)
        && !((lookup is Unique) && live_type && id_matches)),
))]
pub(super) fn provider_admission(
    lookup: UrnPublication,
    can_infer_without_row: bool,
    live_type: bool,
    id_matches: bool,
) -> ProviderAdmission {
    match lookup {
        UrnPublication::Missing => {
            if can_infer_without_row {
                ProviderAdmission::Inferred
            } else {
                ProviderAdmission::Rejected
            }
        }
        UrnPublication::Unique(source) => {
            if live_type && id_matches {
                ProviderAdmission::Bound(source)
            } else {
                ProviderAdmission::Rejected
            }
        }
        UrnPublication::Duplicate | UrnPublication::TooMany => ProviderAdmission::Rejected,
    }
}

#[cfg_attr(flux, flux::sig(fn(base_urn_admitted: bool, provider_type_admitted: bool, suffix_admitted: bool) -> bool[base_urn_admitted && provider_type_admitted && suffix_admitted]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (base_urn_admitted && provider_type_admitted && suffix_admitted),
))]
pub(crate) fn provider_reference_admitted(
    base_urn_admitted: bool,
    provider_type_admitted: bool,
    suffix_admitted: bool,
) -> bool {
    base_urn_admitted && provider_type_admitted && suffix_admitted
}

#[cfg_attr(flux, flux::sig(fn(present: bool, is_string: bool, nonempty: bool, bounded: bool, clean: bool) -> bool[!present || (is_string && nonempty && bounded && clean)]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (!present || (is_string && nonempty && bounded && clean)),
))]
pub(crate) fn optional_id_admitted(
    present: bool,
    is_string: bool,
    nonempty: bool,
    bounded: bool,
    clean: bool,
) -> bool {
    !present || (is_string && nonempty && bounded && clean)
}
