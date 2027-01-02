use super::declared_config::preview::decode::{DecodeError, decode_declarations};
use serde_json::{Map, Value};
use std::collections::TryReserveError;
use thiserror::Error;
#[cfg(inventory_verus)]
use vstd::prelude::*;

mod decision;
mod graph;
mod tokens;

use graph::ReferenceGraph;

#[cfg(kani)]
mod proofs;

const MAX_URN_LEN: usize = 512;
const MAX_RESOURCE_TYPE_LEN: usize = 512;
const MAX_RESOURCE_ID_LEN: usize = 4096;
const MAX_STACK_COMPONENT_LEN: usize = 128;
const MAX_RESOURCE_NAME_LEN: usize = 256;
const MAX_PROVIDER_REF_LEN: usize = MAX_URN_LEN + 2 + MAX_RESOURCE_ID_LEN;
pub(super) const MAX_EXPORT_BYTES: usize = 16 * 1024 * 1024;
const MAX_RESOURCE_COUNT: usize = 100_000;
const MAX_JSON_NODES: usize = 1_000_000;
const STACK_ROOT_TYPE: &str = "pulumi:pulumi:Stack";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct StackIdentity(String);

impl StackIdentity {
    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.0@,))]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PulumiUrn(String);

#[cfg(inventory_verus)]
verus! {
    impl PulumiUrn {
        pub closed spec fn view(&self) -> String {
            self.0
        }

        closed spec fn source_key(&self) -> Seq<char> {
            self.0@
        }
    }
}

impl PulumiUrn {
    pub fn parse(raw: &str) -> Result<Self, PulumiError> {
        if urn_head(raw).is_some_and(|(_, tail)| tokens::untyped_boundary_admitted(tail)) {
            try_copy_string(raw).map(Self)
        } else {
            Err(PulumiError::InvalidUrn)
        }
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.source_key(),))]
    pub fn as_str(&self) -> &str {
        self.key()
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.0@,))]
    pub fn key(&self) -> &str {
        decision::source_urn_key(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PulumiProviderReference(String);

impl PulumiProviderReference {
    pub fn parse(raw: &str) -> Result<Self, PulumiError> {
        if provider_reference_stack(raw).is_some() {
            try_copy_string(raw).map(Self)
        } else {
            Err(PulumiError::InvalidProvider)
        }
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.0@,))]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PulumiResource {
    urn: PulumiUrn,
    resource_type: String,
    id: Option<String>,
    provider: Option<PulumiProviderReference>,
}

#[cfg(inventory_verus)]
verus! {
    impl PulumiResource {
        pub closed spec fn payload(&self) -> (PulumiUrn, String, Option<String>, Option<PulumiProviderReference>) {
            (self.urn, self.resource_type, self.id, self.provider)
        }
    }
}

impl PulumiResource {
    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result == &self.urn))]
    pub fn urn(&self) -> &PulumiUrn {
        &self.urn
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.payload().1@,))]
    pub fn resource_type(&self) -> &str {
        &self.resource_type
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match (result, self.payload().2) {
            (Some(id), Some(expected)) => id@ == expected@,
            (None, None) => true,
            _ => false,
        },
    ))]
    pub fn id(&self) -> Option<&str> {
        Some(self.id.as_ref()?.as_str())
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match (result, self.payload().3) {
            (Some(provider), Some(expected)) => *provider == expected,
            (None, None) => true,
            _ => false,
        },
    ))]
    pub fn provider(&self) -> Option<&PulumiProviderReference> {
        self.provider.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PulumiExport {
    stack: Option<StackIdentity>,
    resources: Vec<PulumiResource>,
    #[cfg(inventory_verus)]
    decoded_rows: Ghost<Seq<Value>>,
    #[cfg(inventory_verus)]
    decoded_document: Ghost<Value>,
    #[cfg(inventory_verus)]
    decoded_bytes: Ghost<Seq<u8>>,
}

#[cfg(inventory_verus)]
verus! {
    impl PulumiExport {
        pub closed spec fn payload(&self) -> (Option<StackIdentity>, Seq<PulumiResource>) {
            (self.stack, self.resources@)
        }
    }
}

impl PulumiExport {
    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match (result, self.stack) {
            (Some(identity), Some(expected)) => *identity == expected,
            (None, None) => true,
            _ => false,
        },
    ))]
    pub fn stack(&self) -> Option<&StackIdentity> {
        self.stack.as_ref()
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.resources@,))]
    pub fn resources(&self) -> &[PulumiResource] {
        self.resources.as_slice()
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.resources@,))]
    pub fn declarations(&self) -> impl Iterator<Item = &PulumiResource> {
        self.resources.iter()
    }

    pub(super) fn into_declarations(self) -> impl Iterator<Item = (String, String)> {
        self.resources.into_iter().map(|resource| {
            let PulumiUrn(urn) = resource.urn;
            (urn, resource.resource_type)
        })
    }

    #[must_use]
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result is Some ==> result->Some_0.urn.source_key() == urn@
            && result->Some_0.urn.0@ == urn@
            && exists |i:int| 0 <= i < self.resources@.len()
                && #[trigger] self.resources@[i] == *result->Some_0,
        (result is Some) == (exists |i:int|
            0 <= i < self.resources@.len()
                && #[trigger] self.resources@[i].urn.source_key() == urn@),
    ))]
    pub fn by_urn(&self, urn: &str) -> Option<&PulumiResource> {
        let wanted = decision::source_urn_key(urn);
        let resources = self.resources.as_slice();
        let mut index = 0_usize;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant index as int <= resources@.len(), resources@ == self.resources@, wanted@ == urn@,
            invariant forall |i:int| 0 <= i < index as int
                ==> #[trigger] resources@[i].urn.source_key() != wanted@,
            decreases resources@.len() - index as int,
        ))]
        while let Some(resource) = resources.get(index) {
            if resource.urn.key() == wanted {
                return Some(resource);
            }
            index = index.saturating_add(1);
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PulumiError {
    #[error("pulumi export is not valid supported stack export JSON")]
    MalformedExport,
    #[error("pulumi export deployment resources array is absent or malformed")]
    MissingResources,
    #[error("pulumi export is incomplete")]
    IncompleteExport,
    #[error("pulumi export exceeds the byte limit")]
    ExportTooLarge,
    #[error("pulumi export exceeds the JSON structure limit")]
    ExportTooComplex,
    #[error("pulumi export contains a duplicate JSON object key")]
    DuplicateField,
    #[error("pulumi export version is unsupported: {0}")]
    UnsupportedVersion(i64),
    #[error("pulumi export contains an unsupported deployment feature")]
    UnsupportedFeature,
    #[error("pulumi resource entry is invalid")]
    InvalidResource,
    #[error("pulumi resource URN is absent or malformed")]
    InvalidUrn,
    #[error("pulumi resource type is absent or malformed")]
    InvalidType,
    #[error("pulumi resource id is invalid")]
    InvalidId,
    #[error("pulumi resource provider is invalid")]
    InvalidProvider,
    #[error("pulumi export declares the same resource URN more than once")]
    DuplicateUrn,
    #[error("pulumi export resources do not share one stack identity")]
    InconsistentStack,
}

#[derive(Clone, Copy)]
#[cfg_attr(inventory_verus, verus_verify)]
struct StackParts<'a> {
    stack: &'a str,
    project: &'a str,
}

impl StackParts<'_> {
    fn same_stack(&self, other: &StackParts<'_>) -> bool {
        self.stack == other.stack && self.project == other.project
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
struct ParsedResource<'a> {
    urn: &'a str,
    resource_type: &'a str,
    id: Option<&'a str>,
    provider: Option<&'a str>,
    deleting: bool,
    #[cfg(inventory_verus)]
    decoded_source: Ghost<(&'a Value, DecodedResourceFields<'a>)>,
}

#[derive(Clone, Copy)]
#[cfg_attr(inventory_verus, verus_verify)]
struct DecodedResourceFields<'a> {
    urn: Option<&'a Value>,
    resource_type: Option<&'a Value>,
    parent: Option<&'a Value>,
    custom: Option<&'a Value>,
    id: Option<&'a Value>,
    provider: Option<&'a Value>,
    delete: Option<&'a Value>,
    pending: Option<&'a Value>,
    init_errors: Option<&'a Value>,
    inputs: Option<&'a Value>,
}

#[cfg_attr(inventory_verus, verus_verify)]
struct DecodedRow<'a> {
    entry: &'a Value,
    object: &'a Map<String, Value>,
    fields: DecodedResourceFields<'a>,
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn decoded_text(field: Option<&Value>) -> Option<Seq<char>> {
        match field {
            Some(Value::String(text)) => Some(text@),
            _ => None,
        }
    }
    closed spec fn decode_result_belongs_to(
        bytes: &[u8], decoded: Result<Value, PulumiError>,
    ) -> bool {
        decoded == decode_pulumi_export(bytes)
    }

    closed spec fn decoded_parent(field: Option<&Value>) -> Result<Option<Seq<char>>, PulumiError> {
        match field {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(parent)) if parent@.len() == 0 => Ok(None),
            Some(Value::String(parent)) => Ok(Some(parent@)),
            _ => Err(PulumiError::InvalidUrn),
        }
    }

    closed spec fn decoded_optional_text(field: Option<&Value>, parsed: Option<&str>) -> bool {
        match (field, parsed) {
            (None | Some(Value::Null), None) => true,
            (Some(Value::String(text)), Some(raw)) => text@ == raw@,
            _ => false,
        }
    }

    closed spec fn optional_text_shape(field: Option<&Value>) -> bool {
        match field {
            None | Some(Value::Null) | Some(Value::String(_)) => true,
            _ => false,
        }
    }

    closed spec fn decoded_flag(field: Option<&Value>) -> Option<bool> {
        match field {
            None => Some(false),
            Some(Value::Bool(value)) => Some(*value),
            _ => None,
        }
    }

    closed spec fn row_status(
        delete: Option<&Value>, pending: Option<&Value>, init_errors: Option<&Value>,
    ) -> Result<bool, PulumiError> {
        match (decoded_flag(delete), decoded_flag(pending)) {
            (Some(deleting), Some(false)) => match init_errors {
                None => Ok(deleting),
                Some(Value::Array(errors)) if errors@.len() == 0 => Ok(deleting),
                Some(Value::Array(_)) => Err(PulumiError::IncompleteExport),
                _ => Err(PulumiError::InvalidResource),
            },
            (Some(_), Some(true)) => Err(PulumiError::IncompleteExport),
            _ => Err(PulumiError::InvalidResource),
        }
    }

    closed spec fn custom_field_shape(custom: Option<&Value>) -> bool {
        match custom {
            None | Some(Value::Bool(_)) => true,
            _ => false,
        }
    }

    closed spec fn input_map_shape(inputs: Option<&Value>) -> bool {
        match inputs {
            None | Some(Value::Object(_)) => true,
            _ => false,
        }
    }

    closed spec fn decoded_field_shape_admitted(fields: DecodedResourceFields) -> bool {
        decoded_text(fields.urn) is Some && decoded_text(fields.resource_type) is Some
            && decoded_parent(fields.parent) is Ok && custom_field_shape(fields.custom)
            && optional_text_shape(fields.id) && optional_text_shape(fields.provider)
            && row_status(fields.delete, fields.pending, fields.init_errors) is Ok
            && input_map_shape(fields.inputs)
    }

    impl ParsedResource<'_> {
        closed spec fn retains_decoded_fields(&self) -> bool {
            let fields = self.decoded_source@.1;
            decoded_field_shape_admitted(fields)
                && decoded_text(fields.urn) == Some(self.urn@)
                && decoded_text(fields.resource_type) == Some(self.resource_type@)
                && decoded_optional_text(fields.id, self.id)
                && decoded_optional_text(fields.provider, self.provider)
                && row_status(fields.delete, fields.pending, fields.init_errors) == Ok(self.deleting)
        }
    }

    closed spec fn live_indices(rows: Seq<ParsedResource>, end: int) -> Seq<int>
        recommends 0 <= end <= rows.len(),
        decreases end
    {
        if end <= 0 {
            Seq::empty()
        } else if rows[end - 1].deleting {
            live_indices(rows, end - 1)
        } else {
            live_indices(rows, end - 1).push(end - 1)
        }
    }

    closed spec fn declaration_position(rows: Seq<ParsedResource>, source: int) -> int
        recommends 0 <= source <= rows.len(),
    {
        live_indices(rows, source).len() as int
    }

    closed spec fn projects_live_prefix(
        rows: Seq<ParsedResource>, end: int, output: Seq<PulumiResource>,
    ) -> bool
        recommends 0 <= end <= rows.len(),
    {
        let order = live_indices(rows, end);
        output.len() == order.len()
            && output.len() <= end
            && (forall |i:int| 0 <= i < output.len() ==> {
                let source = order[i];
                0 <= source < end && !rows[source].deleting
                    && declaration_position(rows, source) == i
                    && (#[trigger] output[i]).matches_row(rows[source])
            })
            && (forall |i:int, j:int| 0 <= i < j < output.len()
                ==> #[trigger] order[i] < #[trigger] order[j])
            && (forall |source:int| 0 <= source < end && !(#[trigger] rows[source]).deleting ==> {
                let position = declaration_position(rows, source);
                0 <= position < output.len() && order[position] == source
                    && output[position].matches_row(rows[source])
            })
    }

    closed spec fn live_urns_unique(rows: Seq<ParsedResource>) -> bool {
        forall |i:int, j:int| 0 <= i < j < rows.len()
            && !(#[trigger] rows[i]).deleting && !(#[trigger] rows[j]).deleting
            ==> rows[i].urn@ != rows[j].urn@
    }

    closed spec fn every_deleted_urn_has_live_row(rows: Seq<ParsedResource>) -> bool {
        forall |i:int| 0 <= i < rows.len() && (#[trigger] rows[i]).deleting
            ==> exists |j:int| 0 <= j < rows.len() && !(#[trigger] rows[j]).deleting
                && rows[j].urn@ == rows[i].urn@
    }

    closed spec fn declarations_unique(output: Seq<PulumiResource>) -> bool {
        forall |i:int, j:int| 0 <= i < j < output.len()
            ==> (#[trigger] output[i]).urn.source_key() != (#[trigger] output[j]).urn.source_key()
    }

    closed spec fn exact_urn_keyed_publication(output: Seq<PulumiResource>) -> bool {
        declarations_unique(output)
            && forall |i:int| 0 <= i < output.len()
                ==> (#[trigger] output[i]).urn.0@ == output[i].urn.source_key()
    }

    proof fn extend_live_projection(
        rows: Seq<ParsedResource>, end: int, before: Seq<PulumiResource>, after: Seq<PulumiResource>,
    )
        requires
            0 <= end < rows.len(),
            projects_live_prefix(rows, end, before),
            if rows[end].deleting {
                after == before
            } else {
                after.len() == before.len() + 1
                    && after == before.push(after[before.len() as int])
                    && after[before.len() as int].matches_row(rows[end])
            },
        ensures projects_live_prefix(rows, end + 1, after),
    {
        let order = live_indices(rows, end);
        let next = live_indices(rows, end + 1);
        assert(next == if rows[end].deleting { order } else { order.push(end) });
        assert(after.len() == next.len() && after.len() <= end + 1);
        assert forall |i:int| 0 <= i < after.len() implies {
            let source = next[i];
            0 <= source < end + 1 && !rows[source].deleting
                && declaration_position(rows, source) == i
                && (#[trigger] after[i]).matches_row(rows[source])
        } by {
            if i < before.len() {
                assert(next[i] == order[i]);
                assert(after[i] == before[i]);
            } else {
                assert(i == before.len());
                assert(next[i] == end);
                assert(declaration_position(rows, end) == before.len());
            }
        }
        assert forall |i:int, j:int| 0 <= i < j < after.len()
            implies #[trigger] next[i] < #[trigger] next[j] by {
            assert(i < before.len());
            assert(next[i] == order[i]);
            assert(after[i].matches_row(rows[next[i]]));
            assert(0 <= order[i] < end);
            if j < before.len() {
                assert(next[j] == order[j]);
            } else {
                assert(next[j] == end);
            }
        }
        assert forall |source:int| 0 <= source < end + 1 && !(#[trigger] rows[source]).deleting
            implies {
                let position = declaration_position(rows, source);
                0 <= position < after.len() && next[position] == source
                    && after[position].matches_row(rows[source])
            } by {
            let position = declaration_position(rows, source);
            if source == end {
                assert(position == before.len());
                assert(next[position] == end);
            } else {
                assert(0 <= position < before.len() && order[position] == source);
                assert(next[position] == order[position]);
                assert(after[position] == before[position]);
            }
        }
    }

    proof fn projected_keys_are_unique(rows: Seq<ParsedResource>, output: Seq<PulumiResource>)
        requires projects_live_prefix(rows, rows.len() as int, output), live_urns_unique(rows),
        ensures exact_urn_keyed_publication(output),
    {
        assert forall |i:int, j:int| 0 <= i < j < output.len()
            implies (#[trigger] output[i]).urn.source_key() != (#[trigger] output[j]).urn.source_key() by {
            let order = live_indices(rows, rows.len() as int);
            let left = order[i];
            let right = order[j];
            assert(0 <= left < right < rows.len());
            assert(!rows[left].deleting && !rows[right].deleting);
            assert(output[i].matches_row(rows[left]));
            assert(output[j].matches_row(rows[right]));
            assert(rows[left].urn@ != rows[right].urn@);
        }
        assert forall |i:int| 0 <= i < output.len()
            implies (#[trigger] output[i]).urn.0@ == output[i].urn.source_key() by {
            let order = live_indices(rows, rows.len() as int);
            let source = order[i];
            assert(output[i].matches_row(rows[source]));
        }
    }

    impl PulumiResource {
        closed spec fn matches_row(&self, row: ParsedResource) -> bool {
            self.urn.source_key() == row.urn@
                && self.urn.0@ == row.urn@
                && self.resource_type@ == row.resource_type@
                && match (self.id, row.id) {
                    (Some(value), Some(raw)) => value@ == raw@,
                    (None, None) => true,
                    _ => false,
                }
                && match (self.provider, row.provider) {
                    (Some(value), Some(raw)) => value.0@ == raw@,
                    (None, None) => true,
                    _ => false,
                }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    bytes@.len() > MAX_EXPORT_BYTES ==> result == Err(PulumiError::ExportTooLarge),
    decode_pulumi_export(bytes) is Err
        ==> result == Err(decode_pulumi_export(bytes)->Err_0),
        decode_pulumi_export(bytes) is Ok
        && parse_pulumi_export_value(&decode_pulumi_export(bytes)->Ok_0) is Err
        ==> result == Err(
            parse_pulumi_export_value(&decode_pulumi_export(bytes)->Ok_0)->Err_0,
        ),
    (result is Ok) == (decode_pulumi_export(bytes) is Ok
        && parse_pulumi_export_value(&decode_pulumi_export(bytes)->Ok_0) is Ok),
    result is Ok ==> decode_pulumi_export(bytes) is Ok
        && parse_pulumi_export_value(&decode_pulumi_export(bytes)->Ok_0) is Ok
        && result->Ok_0.decoded_document@ == decode_pulumi_export(bytes)->Ok_0
        && public_payload_matches_decoding(
            decode_pulumi_export(bytes)->Ok_0,
            result->Ok_0,
        ) && exact_urn_keyed_publication(result->Ok_0.resources@)
        && result->Ok_0.resources@.len() <= 100_000
        && decode_declarations(bytes, MAX_JSON_NODES, MAX_RESOURCE_COUNT) is Ok
        && result->Ok_0.decoded_document@
            == decode_declarations(bytes, MAX_JSON_NODES, MAX_RESOURCE_COUNT)->Ok_0
        && result->Ok_0.decoded_bytes@ == bytes@,
))]
pub fn parse_pulumi_export(bytes: &[u8]) -> Result<PulumiExport, PulumiError> {
    parse_decoded_document(bytes, decode_pulumi_export(bytes))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires decode_result_belongs_to(bytes, decoded),
    ensures
    decoded is Err ==> result == Err(decoded->Err_0),
    decoded is Ok && parse_pulumi_export_value(&decoded->Ok_0) is Err
        ==> result == Err(parse_pulumi_export_value(&decoded->Ok_0)->Err_0),
    (result is Ok) == (decoded is Ok
        && parse_pulumi_export_value(&decoded->Ok_0) is Ok),
    decoded is Ok && parse_pulumi_export_value(&decoded->Ok_0) is Ok
        ==> result is Ok && public_payload_matches_decoding(decoded->Ok_0, result->Ok_0)
            && result->Ok_0.decoded_document@ == decoded->Ok_0
            && result->Ok_0.decoded_bytes@ == bytes@,
))]
fn parse_decoded_document(
    bytes: &[u8],
    decoded: Result<Value, PulumiError>,
) -> Result<PulumiExport, PulumiError> {
    match decoded {
        Err(error) => Err(error),
        Ok(value) => {
            let parsed = parse_pulumi_export_value(&value);
            attach_decoded_document(bytes, value, parsed)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    parsed is Err ==> result == Err(parsed->Err_0),
    parsed is Ok ==> result is Ok
        && result->Ok_0.stack == parsed->Ok_0.stack
        && result->Ok_0.resources@ == parsed->Ok_0.resources@
        && result->Ok_0.decoded_rows@ == parsed->Ok_0.decoded_rows@
        && result->Ok_0.decoded_document@ == _document
        && result->Ok_0.decoded_bytes@ == _bytes@,
))]
fn attach_decoded_document(
    _bytes: &[u8],
    _document: Value,
    parsed: Result<PulumiExport, PulumiError>,
) -> Result<PulumiExport, PulumiError> {
    match parsed {
        Err(error) => Err(error),
        Ok(export) => {
            let PulumiExport {
                stack,
                resources,
                #[cfg(inventory_verus)]
                decoded_rows,
                ..
            } = export;
            Ok(PulumiExport {
                stack,
                resources,
                #[cfg(inventory_verus)]
                decoded_rows,
                #[cfg(inventory_verus)]
                decoded_document: Ghost(_document),
                #[cfg(inventory_verus)]
                decoded_bytes: Ghost(_bytes.view()),
            })
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    bytes@.len() > MAX_EXPORT_BYTES ==> result == Err(PulumiError::ExportTooLarge),
    bytes@.len() <= MAX_EXPORT_BYTES ==> result == Err(PulumiError::MalformedExport)
        || result == Err(PulumiError::DuplicateField)
        || result == Err(PulumiError::ExportTooComplex) || result is Ok,
    bytes@.len() <= MAX_EXPORT_BYTES ==>
        result == decision::pulumi_decode_result(decode_declarations(
            bytes,
            MAX_JSON_NODES,
            MAX_RESOURCE_COUNT,
        )),
))]
pub(super) fn decode_pulumi_export(bytes: &[u8]) -> Result<Value, PulumiError> {
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(PulumiError::ExportTooLarge);
    }
    decision::pulumi_decode_result(decode_declarations(
        bytes,
        MAX_JSON_NODES,
        MAX_RESOURCE_COUNT,
    ))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    !(*value is Object) ==> result == Err(PulumiError::MalformedExport),
    (result is Ok) ==> exact_urn_keyed_publication(result->Ok_0.resources@)
        && result->Ok_0.resources@.len() <= result->Ok_0.decoded_rows@.len() <= 100_000
        && publishes_decoded_export(result->Ok_0.decoded_rows@, result->Ok_0),
))]
pub(super) fn parse_pulumi_export_value(value: &Value) -> Result<PulumiExport, PulumiError> {
    let root = value.as_object().ok_or(PulumiError::MalformedExport)?;
    let version = root
        .get("version")
        .and_then(Value::as_i64)
        .ok_or(PulumiError::MalformedExport)?;
    let facts = deployment_facts(root);
    validate_export_header(root, version, &facts)?;
    validate_deployment_features(root, version)?;
    if facts.deployment_is_null {
        return Ok(empty_export());
    }
    let resources_array = root
        .get("deployment")
        .and_then(Value::as_object)
        .and_then(|deployment| deployment.get("resources"));
    let Some(Value::Array(array_resources_array)) = resources_array else {
        return if facts.resources_are_omitted {
            Ok(empty_export())
        } else {
            Err(PulumiError::MissingResources)
        };
    };
    parse_decoded_resources(array_resources_array)
}

#[derive(Clone, Copy)]
struct DeploymentFacts {
    deployment_is_object: bool,
    deployment_is_null: bool,
    resources_is_array: bool,
    resources_are_omitted: bool,
    manifest_present: bool,
    manifest_valid: bool,
    metadata_is_valid: bool,
    has_pending_operations: bool,
    has_integrity_error: bool,
}

fn deployment_facts(root: &Map<String, Value>) -> DeploymentFacts {
    let deployment_value = root.get("deployment");
    let deployment = deployment_value.and_then(Value::as_object);
    let resource_field = deployment.and_then(|object| object.get("resources"));
    let manifest = deployment.and_then(|object| object.get("manifest"));
    let metadata = deployment.and_then(|object| object.get("metadata"));
    DeploymentFacts {
        deployment_is_object: deployment.is_some(),
        deployment_is_null: deployment_value.is_some_and(Value::is_null),
        resources_is_array: resource_field.and_then(Value::as_array).is_some(),
        resources_are_omitted: resource_field.is_none(),
        manifest_present: manifest.is_some(),
        manifest_valid: manifest_admitted_shape(manifest),
        metadata_is_valid: decision::metadata_admitted(
            metadata.is_some(),
            metadata.is_some_and(Value::is_object),
            metadata.is_some_and(Value::is_null),
        ),
        has_pending_operations: deployment
            .and_then(|object| object.get("pending_operations"))
            .is_some_and(|operations| match operations.as_array() {
                Some(present_operations) => !present_operations.is_empty(),
                None => true,
            }),
        has_integrity_error: metadata
            .and_then(Value::as_object)
            .and_then(|item_metadata| item_metadata.get("integrity_error"))
            .is_some_and(|error| !error.is_null()),
    }
}

fn manifest_admitted_shape(manifest: Option<&Value>) -> bool {
    manifest
        .and_then(Value::as_object)
        .is_some_and(|inner_manifest| {
            inner_manifest
                .get("time")
                .and_then(Value::as_str)
                .is_some_and(valid_manifest_time)
                && inner_manifest
                    .get("magic")
                    .and_then(Value::as_str)
                    .is_some()
                && inner_manifest
                    .get("version")
                    .and_then(Value::as_str)
                    .is_some_and(|item_version| !item_version.is_empty())
        })
}

fn validate_export_header(
    root: &Map<String, Value>,
    version: i64,
    facts: &DeploymentFacts,
) -> Result<(), PulumiError> {
    if !facts.metadata_is_valid {
        return Err(PulumiError::MalformedExport);
    }
    if facts.has_pending_operations || facts.has_integrity_error {
        return Err(PulumiError::IncompleteExport);
    }
    let manifest_admitted =
        decision::manifest_admitted(facts.manifest_present, facts.manifest_valid);
    if facts.manifest_present && !manifest_admitted {
        return Err(PulumiError::MalformedExport);
    }
    let version_ok = decision::version_supported(version);
    let resources_admitted = decision::resources_admitted(
        facts.resources_is_array,
        manifest_admitted,
        facts.resources_are_omitted,
    );
    let deployment_admitted = decision::deployment_admitted(
        root.contains_key("deployment"),
        facts.deployment_is_object,
        facts.deployment_is_null,
    );
    if !version_ok {
        return Err(PulumiError::UnsupportedVersion(version));
    }
    if !decision::export_schema_admitted(
        version_ok,
        deployment_admitted,
        facts.deployment_is_null,
        resources_admitted,
    ) {
        return Err(PulumiError::MissingResources);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    resources@.len() == 0 ==> result is Ok && result->Ok_0.stack is None
        && result->Ok_0.resources@.len() == 0,
    resources@.len() > 100_000 ==> result == Err(PulumiError::ExportTooComplex),
    result is Ok ==> exact_urn_keyed_publication(result->Ok_0.resources@)
        && result->Ok_0.resources@.len() <= resources@.len() <= 100_000
        && result->Ok_0.decoded_rows@ == resources@
        && publishes_decoded_rows(resources@, result->Ok_0.resources@)
        && publishes_decoded_export(resources@, result->Ok_0),
    (exists |i:int| 0 <= i < resources@.len() && !((#[trigger] resources@[i]) is Object))
        ==> result is Err,
))]
fn parse_decoded_resources(resources: &[Value]) -> Result<PulumiExport, PulumiError> {
    if !decision::resource_count_admitted(resources.len()) {
        return Err(PulumiError::ExportTooComplex);
    }
    let source = parse_source_rows(resources);
    let published = publish_source_rows(&source);
    let result = match published {
        Ok(export) => Ok(attach_decoded_rows(export, resources)),
        Err(error) => Err(error),
    };
    #[cfg(inventory_verus)]
    proof! { establish_decoded_publication(source, resources@, result); }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.stack == export.stack && result.resources@ == export.resources@
        && result.decoded_rows@ == _rows@
        && result.decoded_document@ == export.decoded_document@,
))]
fn attach_decoded_rows(export: PulumiExport, _rows: &[Value]) -> PulumiExport {
    let PulumiExport {
        stack,
        resources,
        #[cfg(inventory_verus)]
        decoded_document,
        ..
    } = export;
    PulumiExport {
        stack,
        resources,
        #[cfg(inventory_verus)]
        decoded_rows: Ghost(_rows.view()),
        #[cfg(inventory_verus)]
        decoded_document,
        #[cfg(inventory_verus)]
        decoded_bytes: Ghost(Seq::empty()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(export => ensures
    export.stack is None, export.resources@.len() == 0,
))]
fn empty_export() -> PulumiExport {
    PulumiExport {
        stack: None,
        resources: Vec::new(),
        #[cfg(inventory_verus)]
        decoded_rows: Ghost(Seq::empty()),
        #[cfg(inventory_verus)]
        decoded_document: Ghost(Value::Null),
        #[cfg(inventory_verus)]
        decoded_bytes: Ghost(Seq::empty()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
enum ParsedSourceRows<'a> {
    AllocationError,
    RowError(usize, PulumiError),
    Decoded(
        Vec<ParsedResource<'a>>,
        Option<StackParts<'a>>,
        Result<ReferenceGraph, PulumiError>,
    ),
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn decoded_prefix(input: Seq<Value>, rows: Seq<ParsedResource>) -> bool {
        rows.len() <= input.len()
            && forall |i:int| 0 <= i < rows.len()
                ==> *(#[trigger] rows[i]).decoded_source@.0 == input[i]
                    && input[i] is Object && rows[i].retains_decoded_fields()
    }

    closed spec fn source_matches_decoding(source: ParsedSourceRows, input: Seq<Value>) -> bool {
        match source {
            ParsedSourceRows::AllocationError => input.len() > 0,
            ParsedSourceRows::RowError(index, error) => index < input.len()
                && (!(input[index as int] is Object) ==> error == PulumiError::InvalidResource)
                && (exists |prefix: Seq<ParsedResource>| prefix.len() == index
                    && #[trigger] decoded_prefix(input, prefix)),
            ParsedSourceRows::Decoded(rows, stack, references) => rows@.len() == input.len()
                && decoded_prefix(input, rows@)
                && (input.len() == 0 ==> stack is None && references is Ok
                    && references->Ok_0.empty_model()),
        }
    }

    closed spec fn decoded_graph_publication(
        input: Seq<Value>, rows: Seq<ParsedResource>, graph: ReferenceGraph, output: Seq<PulumiResource>,
    ) -> bool {
        rows.len() == input.len() && decoded_prefix(input, rows)
            && graph.admitted(rows) && graph.local_edges_resolve(rows) && graph.acyclic()
            && live_urns_unique(rows) && every_deleted_urn_has_live_row(rows)
            && projects_live_prefix(rows, rows.len() as int, output)
    }

    closed spec fn publishes_decoded_rows(input: Seq<Value>, output: Seq<PulumiResource>) -> bool {
        exists |rows: Seq<ParsedResource>, graph: ReferenceGraph|
            #[trigger] decoded_graph_publication(input, rows, graph, output)
    }

    proof fn extend_decoded_prefix(input: Seq<Value>, before: Seq<ParsedResource>, row: ParsedResource)
        requires
            decoded_prefix(input, before),
            before.len() < input.len(),
            *row.decoded_source@.0 == input[before.len() as int],
            input[before.len() as int] is Object,
            row.retains_decoded_fields(),
        ensures decoded_prefix(input, before.push(row)),
    {
        let after = before.push(row);
        assert forall |i:int| 0 <= i < after.len()
            implies *(#[trigger] after[i]).decoded_source@.0 == input[i]
                && input[i] is Object && after[i].retains_decoded_fields() by {
            if i == before.len() {
                assert(after[i] == row);
            } else {
                assert(after[i] == before[i]);
            }
        }
    }

    closed spec fn source_result(source: ParsedSourceRows, result: Result<PulumiExport, PulumiError>) -> bool {
        match source {
            ParsedSourceRows::AllocationError => result == Err(PulumiError::ExportTooComplex),
            ParsedSourceRows::RowError(_, error) => result == Err(error),
            ParsedSourceRows::Decoded(rows, stack, Ok(graph)) => if graph.admitted(rows@) {
                graph.acyclic() && graph.local_edges_resolve(rows@)
                    && source_publication(rows@, stack, result)
            } else {
                result == Err(graph.rejection())
            },
            ParsedSourceRows::Decoded(_, _, Err(error)) => result == Err(error),
        }
    }

    proof fn establish_decoded_publication(
        source: ParsedSourceRows, input: Seq<Value>, result: Result<PulumiExport, PulumiError>,
    )
        requires source_matches_decoding(source, input), source_result(source, result),
        ensures
            input.len() == 0 ==> result is Ok && result->Ok_0.stack is None
                && result->Ok_0.resources@.len() == 0,
            result is Ok ==> declarations_unique(result->Ok_0.resources@)
                && result->Ok_0.resources@.len() <= input.len()
                && publishes_decoded_rows(input, result->Ok_0.resources@)
                && publishes_decoded_export(input, result->Ok_0),
            (exists |i:int| 0 <= i < input.len() && !((#[trigger] input[i]) is Object))
                ==> result is Err,
    {
        reveal(source_result);
        if let ParsedSourceRows::Decoded(rows, stack, Ok(graph)) = source {
            if input.len() == 0 {
                graph.empty_model_is_admitted(rows@);
            }
            if let Ok(export) = result {
                assert(graph.admitted(rows@));
                assert(decoded_prefix(input, rows@));
                assert(projects_live_prefix(rows@, input.len() as int, export.resources@));
                assert(decoded_graph_publication(input, rows@, graph, export.resources@));
                assert(source_publication(rows@, stack, result));
                assert(publishes_decoded_rows(input, export.resources@));
                assert(publishes_decoded_export(input, export));
                assert forall |i:int| 0 <= i < input.len() implies (#[trigger] input[i]) is Object by {
                    assert(rows@[i].retains_decoded_fields());
                }
            }
        }
    }

    closed spec fn source_publication(
        rows: Seq<ParsedResource>, stack_parts: Option<StackParts>, result: Result<PulumiExport, PulumiError>,
    ) -> bool {
        (match result {
            Ok(export) => live_urns_unique(rows) && every_deleted_urn_has_live_row(rows)
                && projects_live_prefix(rows, rows.len() as int, export.resources@)
                && exact_urn_keyed_publication(export.resources@)
                && match (stack_parts, export.stack) {
                    (None, None) => true,
                    (Some(parts), Some(identity)) => identity.0@ == parts.stack@ + "::"@ + parts.project@,
                    _ => false,
                },
            Err(PulumiError::DuplicateUrn) => exists |i:int, j:int| 0 <= i < j < rows.len()
                && !(#[trigger] rows[i]).deleting && !(#[trigger] rows[j]).deleting
                && rows[i].urn@ == rows[j].urn@,
            Err(PulumiError::IncompleteExport) => exists |i:int| 0 <= i < rows.len()
                && (#[trigger] rows[i]).deleting
                && (forall |j:int| 0 <= j < rows.len() && !(#[trigger] rows[j]).deleting
                    ==> rows[j].urn@ != rows[i].urn@),
            Err(PulumiError::ExportTooComplex) => rows.len() > 0 || stack_parts is Some,
            Err(_) => false,
        }) && (rows.len() == 0 && stack_parts is None ==> result is Ok
            && result->Ok_0.stack is None && result->Ok_0.resources@.len() == 0)
    }

    closed spec fn publishes_decoded_export(input: Seq<Value>, export: PulumiExport) -> bool {
        export.decoded_rows@ == input
            && exact_urn_keyed_publication(export.resources@)
            && exists |rows: Seq<ParsedResource>, stack: Option<StackParts>, graph: ReferenceGraph|
                decoded_graph_publication(input, rows, graph, export.resources@)
                    && source_publication(rows, stack, Ok(export))
    }

    closed spec fn public_payload_matches_decoding(decoded: Value, export: PulumiExport) -> bool {
        export.decoded_document@ == decoded
            && publishes_decoded_export(export.decoded_rows@, export)
    }

    proof fn publication_outcome_matches_validated_keys(
        rows: Seq<ParsedResource>, stack: Option<StackParts>, result: Result<PulumiExport, PulumiError>,
    )
        requires source_publication(rows, stack, result),
        ensures result != Err(PulumiError::ExportTooComplex)
            ==> ((result is Ok) == (live_urns_unique(rows) && every_deleted_urn_has_live_row(rows))),
    {
        if live_urns_unique(rows) && every_deleted_urn_has_live_row(rows) {
            match result {
                Err(PulumiError::DuplicateUrn) => {
                    let (i, j) = choose |i:int, j:int| 0 <= i < j < rows.len()
                        && !rows[i].deleting && !rows[j].deleting && rows[i].urn@ == rows[j].urn@;
                    assert(rows[i].urn@ != rows[j].urn@);
                },
                Err(PulumiError::IncompleteExport) => {
                    let i = choose |i:int| 0 <= i < rows.len() && rows[i].deleting
                        && (forall |j:int| 0 <= j < rows.len() && !(#[trigger] rows[j]).deleting
                            ==> rows[j].urn@ != rows[i].urn@);
                    assert(exists |j:int| 0 <= j < rows.len() && !(#[trigger] rows[j]).deleting
                        && rows[j].urn@ == rows[i].urn@);
                    let j = choose |j:int| 0 <= j < rows.len() && !rows[j].deleting
                        && rows[j].urn@ == rows[i].urn@;
                    assert(rows[j].urn@ != rows[i].urn@);
                },
                _ => {},
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(source => ensures
    source_matches_decoding(source, resources_array@),
))]
fn parse_source_rows(resources_array: &[Value]) -> ParsedSourceRows<'_> {
    if resources_array.is_empty() {
        return ParsedSourceRows::Decoded(Vec::new(), None, Ok(ReferenceGraph::new()));
    }
    let mut stack_parts = None;
    let mut resources = Vec::new();
    if resources.try_reserve_exact(resources_array.len()).is_err() {
        return ParsedSourceRows::AllocationError;
    }
    let mut evidence = match RowEvidence::new(resources_array) {
        Ok(evidence) => evidence,
        Err(_) => return ParsedSourceRows::AllocationError,
    };
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= resources_array@.len(), resources@.len() == index,
            decoded_prefix(resources_array@, resources@),
        decreases resources_array@.len() - index as int,
    ))]
    while let Some(entry) = resources_array.get(index) {
        #[cfg(inventory_verus)]
        proof! {
            assert(exists |prefix: Seq<ParsedResource>| prefix.len() == index
                && #[trigger] decoded_prefix(resources_array@, prefix));
        }
        #[cfg(inventory_verus)]
        proof! { assert(*entry == resources_array@[index as int]); }
        let parsed = parse_resource(
            entry,
            index,
            &mut stack_parts,
            resources_array,
            &mut evidence,
        );
        #[cfg(inventory_verus)]
        proof! {
            if let Ok(row) = parsed {
                extend_decoded_prefix(resources_array@, resources@, row);
            }
        }
        resources = match record_source_row(resources, parsed) {
            Ok(resolved_resources) => resolved_resources,
            Err(rejected) => return rejected,
        };
        index = index.saturating_add(1);
    }
    let references = evidence.prepare_reference_graph();
    ParsedSourceRows::Decoded(resources, stack_parts, references)
}

#[inline]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(recorded => ensures
    match parsed {
        Ok(row) => recorded is Ok && recorded->Ok_0@ == rows@.push(row)
            && recorded->Ok_0@[rows@.len() as int] == row
            && (forall |i:int| 0 <= i < rows@.len()
                ==> (#[trigger] recorded->Ok_0@[i]) == rows@[i]),
        Err(error) => recorded == Err(ParsedSourceRows::RowError(rows@.len() as usize, error)),
    },
))]
fn record_source_row<'a>(
    mut rows: Vec<ParsedResource<'a>>,
    parsed: Result<ParsedResource<'a>, PulumiError>,
) -> Result<Vec<ParsedResource<'a>>, ParsedSourceRows<'a>> {
    match parsed {
        Ok(row) => {
            rows.push(row);
            Ok(rows)
        }
        Err(error) => Err(ParsedSourceRows::RowError(rows.len(), error)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires match *source {
        ParsedSourceRows::Decoded(rows, _, _) => rows@.len() <= 100_000,
        _ => true,
    },
    ensures source_result(*source, result),
        match *source {
            ParsedSourceRows::Decoded(rows, _, Ok(graph)) =>
                ((!graph.local_edges_resolve(rows@) || !graph.acyclic())
                    ==> result == Err(graph.rejection()))
                && (result != Err(PulumiError::ExportTooComplex)
                    ==> ((result is Ok) == (graph.admitted(rows@) && live_urns_unique(rows@)
                        && every_deleted_urn_has_live_row(rows@)))),
            _ => true,
        },
))]
fn publish_source_rows(source: &ParsedSourceRows<'_>) -> Result<PulumiExport, PulumiError> {
    match source {
        ParsedSourceRows::AllocationError => Err(PulumiError::ExportTooComplex),
        ParsedSourceRows::RowError(_index, error) => Err(*error),
        ParsedSourceRows::Decoded(_, _, Err(error)) => Err(*error),
        ParsedSourceRows::Decoded(rows, stack, Ok(graph)) => {
            graph.certify(rows)?;
            let result = publish_resource_rows(rows, stack);
            #[cfg(inventory_verus)]
            proof! { publication_outcome_matches_validated_keys(rows@, *stack, result); }
            result
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires rows@.len() <= 100_000,
    ensures source_publication(rows@, *stack_parts, result),
))]
fn publish_resource_rows(
    rows: &[ParsedResource<'_>],
    stack_parts: &Option<StackParts<'_>>,
) -> Result<PulumiExport, PulumiError> {
    if rows.is_empty() && stack_parts.is_none() {
        return Ok(empty_export());
    }
    validate_resource_rows(rows)?;
    let stack = match stack_parts {
        Some(parts) => Some(stack_identity(parts)?),
        None => None,
    };
    let declaration_count = count_live_rows(rows);
    let mut declarations = Vec::new();
    if declarations.try_reserve_exact(declaration_count).is_err() {
        return Err(PulumiError::ExportTooComplex);
    }
    let resources = project_live_rows(rows, declarations)?;
    #[cfg(inventory_verus)]
    proof! { projected_keys_are_unique(rows@, resources@); }
    Ok(PulumiExport {
        stack,
        resources,
        #[cfg(inventory_verus)]
        decoded_rows: Ghost(Seq::empty()),
        #[cfg(inventory_verus)]
        decoded_document: Ghost(Value::Null),
        #[cfg(inventory_verus)]
        decoded_bytes: Ghost(Seq::empty()),
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Err) ==> result->Err_0 == PulumiError::ExportTooComplex,
    (result is Ok) ==> result->Ok_0.0@ == parts.stack@ + "::"@ + parts.project@,
))]
fn stack_identity(parts: &StackParts<'_>) -> Result<StackIdentity, PulumiError> {
    let size = parts
        .stack
        .len()
        .checked_add(2)
        .and_then(|size| size.checked_add(parts.project.len()))
        .ok_or(PulumiError::ExportTooComplex)?;
    let mut identity = String::new();
    if identity.try_reserve_exact(size).is_err() {
        return Err(PulumiError::ExportTooComplex);
    }
    identity.push_str(parts.stack);
    identity.push_str("::");
    identity.push_str(parts.project);
    Ok(StackIdentity(identity))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(count => ensures
    count == live_indices(rows@, rows@.len() as int).len(),
))]
fn count_live_rows(rows: &[ParsedResource<'_>]) -> usize {
    let mut count = 0_usize;
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant count <= index <= rows@.len(),
            count == live_indices(rows@, index as int).len(),
        decreases rows@.len() - index as int,
    ))]
    while let Some(row) = rows.get(index) {
        #[cfg(inventory_verus)]
        proof! {
            assert(live_indices(rows@, index as int + 1) == if row.deleting {
                live_indices(rows@, index as int)
            } else {
                live_indices(rows@, index as int).push(index as int)
            });
        }
        if !row.deleting {
            count = count.saturating_add(1);
        }
        index = index.saturating_add(1);
    }
    count
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(projected =>
    requires declarations@.len() == 0,
    ensures
        match projected {
            Ok(resources) => projects_live_prefix(rows@, rows@.len() as int, resources@),
            Err(error) => error == PulumiError::ExportTooComplex
                && exists |i:int| 0 <= i < rows@.len() && !(#[trigger] rows@[i]).deleting,
        },
))]
fn project_live_rows(
    rows: &[ParsedResource<'_>],
    mut declarations: Vec<PulumiResource>,
) -> Result<Vec<PulumiResource>, PulumiError> {
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= rows@.len(),
            projects_live_prefix(rows@, index as int, declarations@),
        decreases rows@.len() - index as int,
    ))]
    while let Some(row) = rows.get(index) {
        if row.deleting {
            #[cfg(inventory_verus)]
            proof! { extend_live_projection(rows@, index as int, declarations@, declarations@); }
            index = index.saturating_add(1);
            continue;
        }
        let resource = match own_resource(row) {
            Ok(resource) => resource,
            Err(error) => {
                #[cfg(inventory_verus)]
                proof! { assert(rows@[index as int] == *row); }
                return Err(error);
            }
        };
        #[cfg(inventory_verus)]
        proof! {
            extend_live_projection(rows@, index as int, declarations@, declarations@.push(resource));
        }
        declarations.push(resource);
        index = index.saturating_add(1);
    }
    Ok(declarations)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(owned => ensures
    (owned is Ok) ==> owned->Ok_0.matches_row(*row),
    (owned is Err) ==> owned->Err_0 == PulumiError::ExportTooComplex,
))]
fn own_resource(row: &ParsedResource<'_>) -> Result<PulumiResource, PulumiError> {
    Ok(PulumiResource {
        urn: PulumiUrn(try_copy_string(row.urn)?),
        resource_type: try_copy_string(row.resource_type)?,
        id: match row.id {
            Some(id) => Some(try_copy_string(id)?),
            None => None,
        },
        provider: match row.provider {
            Some(raw) => Some(PulumiProviderReference(try_copy_string(raw)?)),
            None => None,
        },
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> result->Ok_0@ == raw@,
    (result is Err) ==> result->Err_0 == PulumiError::ExportTooComplex,
))]
fn try_copy_string(raw: &str) -> Result<String, PulumiError> {
    let mut text = String::new();
    if text.try_reserve_exact(raw.len()).is_err() {
        return Err(PulumiError::ExportTooComplex);
    }
    text.push_str(raw);
    Ok(text)
}

fn validate_deployment_features(
    root: &Map<String, Value>,
    version: i64,
) -> Result<(), PulumiError> {
    if version != 4 {
        return Ok(());
    }
    let Some(features) = root.get("features") else {
        return Ok(());
    };
    let Some(present_features) = features.as_array() else {
        return if features.is_null() {
            Ok(())
        } else {
            Err(PulumiError::MalformedExport)
        };
    };
    for feature in present_features {
        let Some(present_feature) = feature.as_str() else {
            return Err(PulumiError::MalformedExport);
        };
        if !decision::feature_supported(present_feature) {
            return Err(PulumiError::UnsupportedFeature);
        }
    }
    Ok(())
}

fn valid_manifest_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes.get(4) != Some(&b'-')
        || bytes.get(7) != Some(&b'-')
        || bytes.get(10) != Some(&b'T')
        || bytes.get(13) != Some(&b':')
        || bytes.get(16) != Some(&b':')
    {
        return false;
    }
    let Some(year) = decimal_number(bytes.get(0..4)) else {
        return false;
    };
    let Some(month) = decimal_number(bytes.get(5..7)) else {
        return false;
    };
    let Some(day) = decimal_number(bytes.get(8..10)) else {
        return false;
    };
    let Some(hour) = decimal_number(bytes.get(11..13)) else {
        return false;
    };
    let Some(minute) = decimal_number(bytes.get(14..16)) else {
        return false;
    };
    let Some(second) = decimal_number(bytes.get(17..19)) else {
        return false;
    };
    if bytes.get(19).is_some_and(u8::is_ascii_digit)
        || month == 0
        || month > 12
        || hour > 23
        || minute > 59
        || second > 59
    {
        return false;
    }
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        2 if leap_year => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day == 0 || day > month_days {
        return false;
    }
    valid_manifest_fraction_and_zone(bytes, 19)
}

fn decimal_number(bytes: Option<&[u8]>) -> Option<u16> {
    bytes?.iter().try_fold(0_u16, |number, byte| {
        let digit = byte.checked_sub(b'0').filter(|digit| *digit < 10)?;
        number.checked_mul(10)?.checked_add(u16::from(digit))
    })
}

fn valid_manifest_fraction_and_zone(bytes: &[u8], mut position: usize) -> bool {
    if bytes.get(position) == Some(&b'.') {
        position = position.saturating_add(1);
        let fraction_start = position;
        position = manifest_fraction_end(bytes, position);
        if position == fraction_start {
            return false;
        }
    }
    match bytes.get(position) {
        Some(b'Z') => position.checked_add(1) == Some(bytes.len()),
        Some(b'+' | b'-') => {
            let Some(zone_start) = position.checked_add(1) else {
                return false;
            };
            let Some(zone) = bytes.get(zone_start..) else {
                return false;
            };
            zone.len() == 5
                && zone.get(2) == Some(&b':')
                && decimal_number(zone.get(0..2)).is_some_and(|hour| hour <= 23)
                && decimal_number(zone.get(3..5)).is_some_and(|minute| minute <= 59)
        }
        _ => false,
    }
}

fn manifest_fraction_end(bytes: &[u8], mut position: usize) -> usize {
    let Some(remaining) = bytes.get(position..) else {
        return position;
    };
    for &byte in remaining {
        if !byte.is_ascii_digit() {
            break;
        }
        position = position.saturating_add(1);
    }
    position
}

#[derive(Clone, Copy)]
enum ParentType<'a> {
    Unresolved,
    Visiting,
    Resolved(ResolvedParent<'a>),
}

#[derive(Clone, Copy)]
enum ResolvedParent<'a> {
    StackRoot,
    Resource(&'a str),
}

impl ResolvedParent<'_> {
    fn child_type<'a>(self, tail: &'a str, leaf: &str) -> Option<&'a str> {
        let leaf_and_name = match self {
            Self::StackRoot => tail,
            Self::Resource(parent) => tail.strip_prefix(parent)?.strip_prefix('$')?,
        };
        let name = leaf_and_name.strip_prefix(leaf)?.strip_prefix("::")?;
        if !valid_resource_name(name) {
            return None;
        }
        let separator = tail.len().checked_sub(name.len())?.checked_sub(2)?;
        tail.get(..separator)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
enum RowMatch {
    Absent,
    Deleted,
    Live(usize),
}

struct RetiredProvider<'a> {
    key: (&'a str, &'a str),
    position: Option<usize>,
}

struct RowEvidence<'a> {
    keys: Vec<(&'a str, bool, usize)>,
    retired_providers: Vec<RetiredProvider<'a>>,
    types: Vec<ParentType<'a>>,
    path: Vec<usize>,
    graph: ReferenceGraph,
}

impl<'a> RowEvidence<'a> {
    fn new(rows: &'a [Value]) -> Result<Self, TryReserveError> {
        let needs_index = rows.iter().any(has_graph_candidate);
        let mut index = Self {
            keys: Vec::new(),
            retired_providers: Vec::new(),
            types: Vec::new(),
            path: Vec::new(),
            graph: ReferenceGraph::new(),
        };
        if needs_index {
            index.index_rows(rows)?;
            if rows.iter().any(|row| {
                row.get("delete").and_then(Value::as_bool) == Some(true)
                    && has_provider_candidate(row)
            }) {
                index.index_retired_providers(rows)?;
            }
        }
        Ok(index)
    }

    fn index_rows(&mut self, rows: &'a [Value]) -> Result<(), TryReserveError> {
        self.keys.try_reserve_exact(rows.len())?;
        self.types.try_reserve_exact(rows.len())?;
        self.keys
            .extend(rows.iter().enumerate().filter_map(|(position, row)| {
                let urn = row.get("urn")?.as_str()?;
                let deleting = row.get("delete").and_then(Value::as_bool) == Some(true);
                (urn.len() <= MAX_URN_LEN).then_some((urn, deleting, position))
            }));
        self.keys.sort_unstable();
        self.types.resize(rows.len(), ParentType::Unresolved);
        Ok(())
    }

    fn index_retired_providers(&mut self, rows: &'a [Value]) -> Result<(), TryReserveError> {
        for &(urn, _, position) in self.keys.iter().filter(|(_, deleting, _)| *deleting) {
            let Some(id) = rows
                .get(position)
                .and_then(|row| row.get("id"))
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty() && id.len() <= MAX_RESOURCE_ID_LEN)
            else {
                continue;
            };
            self.retired_providers.try_reserve(1)?;
            self.retired_providers.push(RetiredProvider {
                key: (urn, id),
                position: Some(position),
            });
        }
        self.retired_providers
            .sort_unstable_by_key(|entry| entry.key);
        Ok(())
    }

    fn find_row(&self, urn: &str) -> Result<RowMatch, PulumiError> {
        let start = self.keys.partition_point(|(key, _, _)| *key < urn);
        match (self.keys.get(start), self.keys.get(start.saturating_add(1))) {
            (Some(&(key, false, _)), Some(&(next, false, _))) if key == urn && next == urn => {
                Err(PulumiError::DuplicateUrn)
            }
            (Some(&(key, false, position)), _) if key == urn => Ok(RowMatch::Live(position)),
            (Some(&(key, true, _)), _) if key == urn => Ok(RowMatch::Deleted),
            _ => Ok(RowMatch::Absent),
        }
    }

    fn required_parent_index(
        &self,
        parent: &str,
        urn: Option<&Value>,
    ) -> Result<usize, PulumiError> {
        let (parent_stack, _) = urn_head(parent).ok_or(PulumiError::InvalidUrn)?;
        let (identity, _) = urn
            .and_then(Value::as_str)
            .and_then(urn_head)
            .ok_or(PulumiError::InvalidUrn)?;
        if !identity.same_stack(&parent_stack) {
            return Err(PulumiError::InconsistentStack);
        }
        require_live_parent(self.find_row(parent)?)
    }

    fn resolve(
        &mut self,
        rows: &'a [Value],
        mut position: usize,
    ) -> Result<ResolvedParent<'a>, PulumiError> {
        let mut parent_type = None;
        for _ in 0..=rows.len() {
            let state = self
                .types
                .get_mut(position)
                .ok_or(PulumiError::InvalidUrn)?;
            match *state {
                ParentType::Resolved(parent) => {
                    parent_type = Some(parent);
                    break;
                }
                ParentType::Visiting => return Err(PulumiError::InvalidUrn),
                ParentType::Unresolved => *state = ParentType::Visiting,
            }
            self.path
                .try_reserve(1)
                .map_err(|_| PulumiError::ExportTooComplex)?;
            self.path.push(position);
            let row = rows.get(position).ok_or(PulumiError::InvalidUrn)?;
            let Some(parent) = parse_parent_field(row.get("parent"))? else {
                break;
            };
            position = self.required_parent_index(parent, row.get("urn"))?;
        }
        while let Some(present_position) = self.path.pop() {
            let object = rows
                .get(present_position)
                .and_then(Value::as_object)
                .ok_or(PulumiError::InvalidResource)?;
            let custom = object.get("custom");
            let (_, _, _, qualified) =
                parse_row_identity(object.get("urn"), object.get("type"), custom, &parent_type)?;
            let resolved = if parent_type.is_none()
                && qualified == STACK_ROOT_TYPE
                && !matches!(custom, Some(Value::Bool(true)))
            {
                ResolvedParent::StackRoot
            } else {
                ResolvedParent::Resource(qualified)
            };
            let state = self
                .types
                .get_mut(present_position)
                .ok_or(PulumiError::InvalidUrn)?;
            *state = ParentType::Resolved(resolved);
            parent_type = Some(resolved);
        }
        parent_type.ok_or(PulumiError::InvalidUrn)
    }

    fn provider_binding(
        &mut self,
        rows: &'a [Value],
        reference: &ProviderReferenceParts<'_>,
        source_is_live: bool,
    ) -> Result<decision::ProviderAdmission, PulumiError> {
        if !source_is_live {
            if let Some(position) = self.retired_provider(rows, reference)? {
                return Ok(decision::ProviderAdmission::Bound(position));
            }
            if self
                .retired_providers
                .binary_search_by_key(&reference.urn, |entry| entry.key.0)
                .is_ok()
            {
                return Ok(decision::ProviderAdmission::Rejected);
            }
        }
        let position = match self.find_row(reference.urn)? {
            RowMatch::Live(position) => position,
            RowMatch::Deleted => {
                return Ok(decision::ProviderAdmission::Rejected);
            }
            RowMatch::Absent => {
                let standalone = tokens::split_provider_type_and_name(reference.tail, None)
                    .is_some_and(|(qualified, _)| !qualified.contains('$'));
                return Ok(decision::provider_admission(
                    decision::UrnPublication::Missing,
                    standalone,
                    false,
                    false,
                ));
            }
        };
        let row = rows.get(position).ok_or(PulumiError::InvalidResource)?;
        let id_matches = row
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| provider_id_matches(id, reference.id));
        let live_type = id_matches && self.provider_type_matches(rows, row, position, reference)?;
        Ok(decision::provider_admission(
            decision::UrnPublication::Unique(position),
            false,
            live_type,
            id_matches,
        ))
    }

    fn retired_provider(
        &mut self,
        rows: &'a [Value],
        reference: &ProviderReferenceParts<'_>,
    ) -> Result<Option<usize>, PulumiError> {
        let key = (reference.urn, reference.id);
        let start = self
            .retired_providers
            .partition_point(|entry| entry.key < key);
        let mut offset = start;
        let mut matched = None;
        for _ in start..self.retired_providers.len() {
            let Some(entry) = self
                .retired_providers
                .get(offset)
                .filter(|entry| entry.key == key)
            else {
                break;
            };
            let Some(position) = entry.position else {
                break;
            };
            let row = rows.get(position).ok_or(PulumiError::InvalidResource)?;
            if self.provider_type_matches(rows, row, position, reference)? {
                matched = Some(position);
                break;
            }
            offset = offset.saturating_add(1);
        }
        if offset != start {
            let first = self
                .retired_providers
                .get_mut(start)
                .ok_or(PulumiError::InvalidResource)?;
            first.position = matched;
        }
        Ok(matched)
    }

    fn provider_type_matches(
        &mut self,
        rows: &'a [Value],
        row: &'a Value,
        position: usize,
        reference: &ProviderReferenceParts<'_>,
    ) -> Result<bool, PulumiError> {
        let is_custom = row.get("custom").and_then(Value::as_bool) != Some(false);
        if !is_custom {
            return Ok(false);
        }
        let has_parent = has_explicit_parent(row);
        Ok(
            matches!(self.resolve(rows, position)?, ResolvedParent::Resource(qualified)
            if (!qualified.contains('$') || has_parent)
                && tokens::split_provider_type_and_name(reference.tail, Some(qualified)).is_some()),
        )
    }

    fn prepare_reference_graph(self) -> Result<ReferenceGraph, PulumiError> {
        self.graph.prepare(self.path)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    decoded_parent(field) == match result {
        Ok(Some(parent)) => Ok(Some(parent@)),
        Ok(None) => Ok(None),
        Err(error) => Err(error),
    },
    result is Err ==> result == Err(PulumiError::InvalidUrn),
))]
fn parse_parent_field(field: Option<&Value>) -> Result<Option<&str>, PulumiError> {
    match field {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(parent)) if parent.is_empty() => Ok(None),
        Some(Value::String(parent)) => Ok(Some(parent.as_str())),
        Some(_) => Err(PulumiError::InvalidUrn),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match found {
        RowMatch::Live(position) => Ok(position),
        _ => Err(PulumiError::InvalidType),
    },
))]
fn require_live_parent(found: RowMatch) -> Result<usize, PulumiError> {
    match found {
        RowMatch::Live(position) => Ok(position),
        RowMatch::Absent | RowMatch::Deleted => Err(PulumiError::InvalidType),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (live_id@ == reference_id@),
))]
fn provider_id_matches(live_id: &str, reference_id: &str) -> bool {
    live_id == reference_id
}

fn has_explicit_parent(row: &Value) -> bool {
    matches!(row.get("parent"), Some(Value::String(parent)) if !parent.is_empty())
}

fn has_provider_candidate(row: &Value) -> bool {
    row.get("provider")
        .and_then(Value::as_str)
        .is_some_and(|raw| !raw.is_empty() && raw.len() <= MAX_PROVIDER_REF_LEN)
}

fn nonempty_reference_list(value: &Value) -> bool {
    value.as_array().is_some_and(|list| !list.is_empty())
}

fn has_graph_candidate(row: &Value) -> bool {
    has_explicit_parent(row)
        || has_provider_candidate(row)
        || row.get("dependencies").is_some_and(nonempty_reference_list)
        || row.get("replaceWith").is_some_and(nonempty_reference_list)
        || row
            .get("propertyDependencies")
            .and_then(Value::as_object)
            .is_some_and(|map| map.values().any(nonempty_reference_list))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(deleting => ensures
    deleting == row_status(delete, pending, init_errors),
))]
fn parse_row_status(
    delete: Option<&Value>,
    pending: Option<&Value>,
    init_errors: Option<&Value>,
) -> Result<bool, PulumiError> {
    let deleting = match delete {
        None | Some(Value::Bool(false)) => false,
        Some(Value::Bool(true)) => true,
        Some(_) => return Err(PulumiError::InvalidResource),
    };
    match pending {
        None | Some(Value::Bool(false)) => {}
        Some(Value::Bool(true)) => return Err(PulumiError::IncompleteExport),
        Some(_) => return Err(PulumiError::InvalidResource),
    }
    match init_errors {
        None => Ok(deleting),
        Some(Value::Array(errors)) if errors.is_empty() => Ok(deleting),
        Some(Value::Array(_)) => Err(PulumiError::IncompleteExport),
        Some(_) => Err(PulumiError::InvalidResource),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> (*entry) is Object && result->Ok_0.decoded_source@.0 == entry
        && result->Ok_0.retains_decoded_fields(),
    !((*entry) is Object) ==> result == Err(PulumiError::InvalidResource),
))]
fn parse_resource<'a>(
    entry: &'a Value,
    position: usize,
    stack_parts: &mut Option<StackParts<'a>>,
    rows: &'a [Value],
    evidence: &mut RowEvidence<'a>,
) -> Result<ParsedResource<'a>, PulumiError> {
    let Value::Object(object) = entry else {
        return Err(PulumiError::InvalidResource);
    };
    let fields = DecodedResourceFields {
        urn: object.get("urn"),
        resource_type: object.get("type"),
        parent: object.get("parent"),
        custom: object.get("custom"),
        id: object.get("id"),
        provider: object.get("provider"),
        delete: object.get("delete"),
        pending: object.get("pendingReplacement"),
        init_errors: object.get("initErrors"),
        inputs: object.get("inputs"),
    };
    admit_decoded_row(
        &DecodedRow {
            entry,
            object,
            fields,
        },
        position,
        stack_parts,
        rows,
        evidence,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> result->Ok_0.decoded_source@ == (row.entry, row.fields)
        && result->Ok_0.retains_decoded_fields(),
    !decoded_field_shape_admitted(row.fields) ==> result is Err,
    match row_status(row.fields.delete, row.fields.pending, row.fields.init_errors) {
        Err(error) => result == Err(error),
        Ok(_) => if !input_map_shape(row.fields.inputs) {
            result == Err(PulumiError::InvalidResource)
        } else {
            decoded_parent(row.fields.parent) is Err ==> result == Err(PulumiError::InvalidUrn)
        },
    },
))]
fn admit_decoded_row<'a>(
    row: &DecodedRow<'a>,
    position: usize,
    stack_parts: &mut Option<StackParts<'a>>,
    rows: &'a [Value],
    evidence: &mut RowEvidence<'a>,
) -> Result<ParsedResource<'a>, PulumiError> {
    let _entry = row.entry;
    let object = row.object;
    let fields = row.fields;
    let deleting = parse_row_status(fields.delete, fields.pending, fields.init_errors)?;
    validate_input_map(fields.inputs)?;
    let parent = match parse_parent_field(fields.parent)? {
        Some(key) => Some(evidence.required_parent_index(key, fields.urn)?),
        None => None,
    };
    let parent_type = match parent {
        Some(present_position) => Some(evidence.resolve(rows, present_position)?),
        None => None,
    };
    let (urn, resource_type, identity, _) = parse_row_identity(
        fields.urn,
        fields.resource_type,
        fields.custom,
        &parent_type,
    )?;
    let same_stack = stack_parts.is_some_and(|expected| expected.same_stack(&identity));
    if !decision::stack_identity_admitted(stack_parts.is_some(), same_stack) {
        return Err(PulumiError::InconsistentStack);
    }
    let dependency_start = evidence.graph.dependency_count();
    validate_dependencies(object, &identity, rows, evidence, !deleting)?;
    let id = parse_optional_id(fields.id)?;
    let reference = parse_optional_provider(fields.provider, &identity, rows, evidence, !deleting)?;
    let (provider, provider_target) = match reference {
        Some((raw, target)) => (Some(raw), target),
        None => (None, None),
    };
    if !deleting {
        evidence.graph.record(
            rows.len(),
            position,
            &graph::RecordedTargets {
                parent,
                provider: provider_target,
                dependency_start,
            },
        )?;
    }
    *stack_parts = Some(identity);
    #[cfg(inventory_verus)]
    let decoded_source = Ghost((_entry, fields));
    Ok(ParsedResource {
        urn,
        resource_type,
        id,
        provider,
        deleting,
        #[cfg(inventory_verus)]
        decoded_source,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if input_map_shape(inputs) { Ok(()) } else { Err(PulumiError::InvalidResource) },
))]
fn validate_input_map(inputs: Option<&Value>) -> Result<(), PulumiError> {
    match inputs {
        None | Some(Value::Object(_)) => Ok(()),
        _ => Err(PulumiError::InvalidResource),
    }
}

#[derive(Clone, Copy)]
enum DependencyTarget {
    MayBeUnlisted,
    MustBeLive,
}

struct DependencyValidation<'a, 'data> {
    identity: &'a StackParts<'data>,
    rows: &'data [Value],
    evidence: &'a mut RowEvidence<'data>,
    source_is_live: bool,
}

fn validate_dependencies<'a>(
    object: &Map<String, Value>,
    identity: &StackParts<'a>,
    rows: &'a [Value],
    evidence: &mut RowEvidence<'a>,
    source_is_live: bool,
) -> Result<(), PulumiError> {
    let mut validation = DependencyValidation {
        identity,
        rows,
        evidence,
        source_is_live,
    };
    for (field, target) in [
        ("dependencies", DependencyTarget::MayBeUnlisted),
        ("replaceWith", DependencyTarget::MustBeLive),
    ] {
        if let Some(list) = object.get(field) {
            validate_dependency_list(list, &mut validation, target)?;
        }
    }
    if let Some(properties) = object.get("propertyDependencies") {
        properties
            .as_object()
            .ok_or(PulumiError::InvalidResource)?
            .values()
            .try_for_each(|list| {
                validate_dependency_list(list, &mut validation, DependencyTarget::MayBeUnlisted)
            })?;
    }
    Ok(())
}

fn validate_dependency_list(
    value: &Value,
    validation: &mut DependencyValidation<'_, '_>,
    target_policy: DependencyTarget,
) -> Result<(), PulumiError> {
    let dependencies = value.as_array().ok_or(PulumiError::InvalidResource)?;
    dependencies.iter().try_for_each(|entry| {
        let raw = entry.as_str().ok_or(PulumiError::InvalidResource)?;
        let (target, tail) = urn_head(raw).ok_or(PulumiError::InvalidUrn)?;
        let same_stack = validation.identity.same_stack(&target);
        if same_stack && let RowMatch::Live(position) = validation.evidence.find_row(raw)? {
            validation.evidence.resolve(validation.rows, position)?;
            if validation.source_is_live {
                validation.evidence.graph.record_dependency(position)?;
            }
            return Ok(());
        }
        if !tokens::untyped_boundary_admitted(tail) {
            return Err(PulumiError::InvalidUrn);
        }
        if !same_stack {
            return Err(PulumiError::InconsistentStack);
        }
        match target_policy {
            DependencyTarget::MayBeUnlisted => Ok(()),
            DependencyTarget::MustBeLive => Err(PulumiError::InvalidUrn),
        }
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(text => ensures
    decoded_text(field) == match text { Some(raw) => Some(raw@), None => None },
))]
fn decoded_field_text(field: Option<&Value>) -> Option<&str> {
    match field {
        Some(Value::String(text)) => Some(text.as_str()),
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> decoded_text(urn_field) == Some(result->Ok_0.0@)
        && decoded_text(type_field) == Some(result->Ok_0.1@) && custom_field_shape(custom),
    decoded_text(urn_field) is None ==> result == Err(PulumiError::InvalidUrn),
))]
fn parse_row_identity<'a>(
    urn_field: Option<&'a Value>,
    type_field: Option<&'a Value>,
    custom: Option<&Value>,
    parent_type: &Option<ResolvedParent<'_>>,
) -> Result<(&'a str, &'a str, StackParts<'a>, &'a str), PulumiError> {
    let urn = decoded_field_text(urn_field).ok_or(PulumiError::InvalidUrn)?;
    let declared = decoded_field_text(type_field);
    let mode = match custom {
        Some(Value::Bool(false)) => tokens::TypeBoundary::component(declared),
        _ => tokens::TypeBoundary::Inferred,
    };
    let (identity, type_and_name) = urn_head(urn).ok_or(PulumiError::InvalidUrn)?;
    let qualified = match parent_type {
        Some(parent) => {
            (*parent).child_type(type_and_name, declared.ok_or(PulumiError::InvalidType)?)
        }
        None => {
            tokens::split_type_and_name(type_and_name, &mode, None).map(|(qualified, _)| qualified)
        }
    }
    .ok_or(PulumiError::InvalidUrn)?;
    let leaf = qualified
        .rsplit('$')
        .next()
        .ok_or(PulumiError::InvalidUrn)?;
    let resource_type = declared.ok_or(PulumiError::InvalidType)?;
    let valid = match custom {
        Some(Value::Bool(false)) => valid_component_type(resource_type),
        None | Some(Value::Bool(true)) => valid_custom_type(resource_type),
        Some(_) => return Err(PulumiError::InvalidResource),
    };
    if !valid || leaf != resource_type {
        if !matches!(&mode, tokens::TypeBoundary::Component(_))
            && leaf.contains(':')
            && !valid_custom_type(leaf)
        {
            return Err(PulumiError::InvalidUrn);
        }
        return Err(PulumiError::InvalidType);
    }
    Ok((urn, resource_type, identity, qualified))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> decoded_optional_text(value, result->Ok_0) && optional_text_shape(value),
    !optional_text_shape(value) ==> result == Err(PulumiError::InvalidId),
    optional_text_shape(value) && decoded_text(value) is None ==> result == Ok(None),
))]
fn parse_optional_id(value: Option<&Value>) -> Result<Option<&str>, PulumiError> {
    let id = match value {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(id)) => id.as_str(),
        Some(_) => return Err(PulumiError::InvalidId),
    };
    let bounded = id.len() <= MAX_RESOURCE_ID_LEN;
    if !decision::optional_id_admitted(
        true,
        true,
        !id.is_empty(),
        bounded,
        bounded && !has_control(id),
    ) {
        return Err(PulumiError::InvalidId);
    }
    Ok(Some(id))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result is Ok ==> optional_text_shape(value)
        && decoded_optional_text(value, match result->Ok_0 { Some((raw, _)) => Some(raw), None => None }),
    !optional_text_shape(value) ==> result == Err(PulumiError::InvalidProvider),
    optional_text_shape(value) && decoded_text(value) is None ==> result == Ok(None),
))]
fn parse_optional_provider<'a>(
    value: Option<&'a Value>,
    identity: &StackParts<'_>,
    rows: &'a [Value],
    evidence: &mut RowEvidence<'a>,
    source_is_live: bool,
) -> Result<Option<(&'a str, Option<usize>)>, PulumiError> {
    let raw = match value {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(raw)) => raw.as_str(),
        Some(_) => return Err(PulumiError::InvalidProvider),
    };
    let reference = provider_reference_parts(raw).ok_or(PulumiError::InvalidProvider)?;
    let target = match evidence.provider_binding(rows, &reference, source_is_live)? {
        decision::ProviderAdmission::Bound(position) => source_is_live.then_some(position),
        decision::ProviderAdmission::Inferred => None,
        decision::ProviderAdmission::Rejected => return Err(PulumiError::InvalidProvider),
    };
    if !reference.stack.same_stack(identity) {
        return Err(PulumiError::InconsistentStack);
    }
    Ok(Some((raw, target)))
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn indexed_rows(rows: Seq<ParsedResource>, keys: Seq<(&str, usize)>) -> bool {
        (forall |i:int| 0 <= i < keys.len() ==> {
            let index = (#[trigger] keys[i]).1 as int;
            0 <= index < rows.len() && keys[i].0@ == rows[index].urn@
        })
        && (forall |i:int, j:int| 0 <= i < j < keys.len()
            ==> (#[trigger] keys[i]).1 != (#[trigger] keys[j]).1)
        && (forall |source:int| 0 <= source < rows.len()
            ==> exists |i:int| 0 <= i < keys.len() && (#[trigger] keys[i]).1 == source)
    }

    closed spec fn contiguous_keys(keys: Seq<(&str, usize)>) -> bool {
        forall |i:int, j:int, k:int| 0 <= i < j < k < keys.len()
            && (#[trigger] keys[i]).0@ == (#[trigger] keys[k]).0@
            ==> (#[trigger] keys[j]).0@ == keys[i].0@
    }

    closed spec fn key_run(keys: Seq<(&str, usize)>, start: int, end: int) -> bool {
        0 <= start < end <= keys.len()
            && (forall |i:int| 0 <= i < keys.len()
                ==> (((#[trigger] keys[i]).0@ == keys[start].0@) == (start <= i < end)))
    }

    closed spec fn has_one_live(
        rows: Seq<ParsedResource>, keys: Seq<(&str, usize)>, key: Seq<char>,
    ) -> bool {
        (exists |j:int| 0 <= j < keys.len() && keys[j].0@ == key && #[trigger] group_live(rows, keys, j))
            && (forall |j:int, k:int| 0 <= j < k < keys.len() && keys[j].0@ == key && keys[k].0@ == key
                && #[trigger] group_live(rows, keys, j) ==> !#[trigger] group_live(rows, keys, k))
    }

    closed spec fn accepted_key_prefix(rows: Seq<ParsedResource>, keys: Seq<(&str, usize)>, end: int) -> bool {
        forall |i:int| 0 <= i < end ==> has_one_live(rows, keys, (#[trigger] keys[i]).0@)
    }

    proof fn identify_key_run(keys: Seq<(&str, usize)>, start: int, end: int)
        requires
            contiguous_keys(keys),
            0 <= start < end <= keys.len(),
            start == 0 || keys[start - 1].0@ != keys[start].0@,
            end == keys.len() || keys[end].0@ != keys[start].0@,
            forall |i:int| start <= i < end ==> (#[trigger] keys[i]).0@ == keys[start].0@,
        ensures key_run(keys, start, end),
    {
        assert forall |i:int| 0 <= i < keys.len()
            implies (((#[trigger] keys[i]).0@ == keys[start].0@) == (start <= i < end)) by {
            if keys[i].0@ == keys[start].0@ && i < start {
                assert(keys[start - 1].0@ == keys[start].0@);
            }
            if keys[i].0@ == keys[start].0@ && i >= end {
                assert(keys[end].0@ == keys[start].0@);
            }
        }
    }

    proof fn extend_key_prefix(
        rows: Seq<ParsedResource>, keys: Seq<(&str, usize)>, start: int, end: int,
        group: Seq<(&str, usize)>, result: Result<(), PulumiError>,
    )
        requires
            indexed_rows(rows, keys), key_run(keys, start, end),
            group == keys.subrange(start, end),
            accepted_key_prefix(rows, keys, start),
            result == Ok(()) ==> group_has_live(rows, group) && !group_has_duplicate_live(rows, group),
            result == Err(PulumiError::DuplicateUrn) ==> group_has_duplicate_live(rows, group),
            result == Err(PulumiError::IncompleteExport) ==> !group_has_live(rows, group),
        ensures
            result == Ok(()) ==> accepted_key_prefix(rows, keys, end),
            result == Err(PulumiError::DuplicateUrn) ==> !live_urns_unique(rows),
            result == Err(PulumiError::IncompleteExport) ==> !every_deleted_urn_has_live_row(rows),
    {
        if result == Ok(()) {
            let live = choose |i:int| 0 <= i < group.len() && #[trigger] group_live(rows, group, i);
            assert(group[live] == keys[start + live]);
            assert(group_live(rows, keys, start + live));
            let key = keys[start].0@;
            assert(keys[start + live].0@ == key);
            assert forall |j:int, k:int| 0 <= j < k < keys.len()
                && keys[j].0@ == key && keys[k].0@ == key
                && #[trigger] group_live(rows, keys, j) implies !#[trigger] group_live(rows, keys, k) by {
                assert(start <= j < k < end);
                assert(group[j - start] == keys[j]);
                assert(group[k - start] == keys[k]);
                assert(group_live(rows, group, j - start));
                if group_live(rows, keys, k) {
                    assert(group_live(rows, group, k - start));
                    assert(group_has_duplicate_live(rows, group));
                }
            }
            assert(has_one_live(rows, keys, key));
            assert forall |i:int| 0 <= i < end implies
                has_one_live(rows, keys, (#[trigger] keys[i]).0@) by {
                if i >= start {
                    assert(keys[i].0@ == key);
                }
            }
        } else if result == Err(PulumiError::DuplicateUrn) {
            let (i, j) = choose |i:int, j:int| 0 <= i < j < group.len()
                && #[trigger] group_live(rows, group, i) && #[trigger] group_live(rows, group, j);
            assert(group[i] == keys[start + i] && group[j] == keys[start + j]);
            let left = keys[start + i].1 as int;
            let right = keys[start + j].1 as int;
            assert(left != right && rows[left].urn@ == rows[right].urn@);
            assert(!rows[left].deleting && !rows[right].deleting);
            let (first, second) = if left < right { (left, right) } else { (right, left) };
            assert(0 <= first < second < rows.len());
            assert(!rows[first].deleting && !rows[second].deleting);
            assert(rows[first].urn@ == rows[second].urn@);
            assert(!live_urns_unique(rows));
        } else if result == Err(PulumiError::IncompleteExport) {
            assert(group[0] == keys[start]);
            let source = keys[start].1 as int;
            assert(rows[source].deleting);
            if every_deleted_urn_has_live_row(rows) {
                let live = choose |i:int| 0 <= i < rows.len() && !(#[trigger] rows[i]).deleting
                    && rows[i].urn@ == rows[source].urn@;
                let index = choose |i:int| 0 <= i < keys.len() && (#[trigger] keys[i]).1 == live;
                assert(keys[index].0@ == keys[start].0@);
                assert(start <= index < end);
                assert(group[index - start] == keys[index]);
                assert(group_live(rows, group, index - start));
                assert(group_has_live(rows, group));
            }
        }
    }

    proof fn conclude_key_validation(rows: Seq<ParsedResource>, keys: Seq<(&str, usize)>)
        requires indexed_rows(rows, keys), accepted_key_prefix(rows, keys, keys.len() as int),
        ensures live_urns_unique(rows), every_deleted_urn_has_live_row(rows),
    {
        assert forall |i:int, j:int| 0 <= i < j < rows.len()
            && !(#[trigger] rows[i]).deleting && !(#[trigger] rows[j]).deleting
            implies rows[i].urn@ != rows[j].urn@ by {
            let left = choose |k:int| 0 <= k < keys.len() && (#[trigger] keys[k]).1 == i;
            let right = choose |k:int| 0 <= k < keys.len() && (#[trigger] keys[k]).1 == j;
            assert(group_live(rows, keys, left) && group_live(rows, keys, right));
            assert(keys[left].0@ == rows[i].urn@ && keys[right].0@ == rows[j].urn@);
            assert(has_one_live(rows, keys, keys[left].0@));
            if left < right {
                assert(keys[left].0@ != keys[right].0@);
            } else {
                assert(right < left);
                assert(keys[right].0@ != keys[left].0@);
            }
        }
        assert forall |i:int| 0 <= i < rows.len() && (#[trigger] rows[i]).deleting
            implies exists |j:int| 0 <= j < rows.len() && !(#[trigger] rows[j]).deleting
                && rows[j].urn@ == rows[i].urn@ by {
            let index = choose |k:int| 0 <= k < keys.len() && (#[trigger] keys[k]).1 == i;
            assert(keys[index].0@ == rows[i].urn@);
            assert(has_one_live(rows, keys, keys[index].0@));
            let live = choose |k:int| 0 <= k < keys.len() && keys[k].0@ == keys[index].0@
                && #[trigger] group_live(rows, keys, k);
            let j = keys[live].1 as int;
            assert(0 <= j < rows.len() && !rows[j].deleting && rows[j].urn@ == rows[i].urn@);
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires resources@.len() <= 100_000,
    ensures match result {
        Ok(()) => live_urns_unique(resources@) && every_deleted_urn_has_live_row(resources@),
        Err(PulumiError::DuplicateUrn) => !live_urns_unique(resources@),
        Err(PulumiError::IncompleteExport) => !every_deleted_urn_has_live_row(resources@),
        Err(PulumiError::ExportTooComplex) => true,
        Err(_) => false,
    },
))]
fn validate_resource_rows(resources: &[ParsedResource<'_>]) -> Result<(), PulumiError> {
    let mut keys = index_resource_rows(resources)?;
    keys.sort_unstable_by(|left, right| left.0.cmp(right.0));
    validate_key_runs(resources, &keys)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> result->Ok_0@.len() == resources@.len()
        && forall |i:int| 0 <= i < resources@.len()
            ==> (#[trigger] result->Ok_0@[i]) == (resources@[i].urn, i as usize),
    (result is Err) ==> result->Err_0 == PulumiError::ExportTooComplex,
))]
fn index_resource_rows<'a>(
    resources: &[ParsedResource<'a>],
) -> Result<Vec<(&'a str, usize)>, PulumiError> {
    let mut keys = Vec::new();
    if keys.try_reserve_exact(resources.len()).is_err() {
        return Err(PulumiError::ExportTooComplex);
    }
    let mut index = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant index <= resources@.len(), keys@.len() == index,
            forall |i:int| 0 <= i < index as int ==> (#[trigger] keys@[i]) == (resources@[i].urn, i as usize),
        decreases resources@.len() - index as int,
    ))]
    while let Some(resource) = resources.get(index) {
        keys.push((decision::source_urn_key(resource.urn), index));
        index = index.saturating_add(1);
    }
    Ok(keys)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires indexed_rows(resources@, keys@), contiguous_keys(keys@), keys@.len() <= 100_000,
    ensures
        (result == Ok(())) <==> (live_urns_unique(resources@) && every_deleted_urn_has_live_row(resources@)),
        match result {
            Ok(()) => true,
            Err(PulumiError::DuplicateUrn) => !live_urns_unique(resources@),
            Err(PulumiError::IncompleteExport) => !every_deleted_urn_has_live_row(resources@),
            Err(_) => false,
        },
))]
fn validate_key_runs(
    resources: &[ParsedResource<'_>],
    keys: &[(&str, usize)],
) -> Result<(), PulumiError> {
    let mut start = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant indexed_rows(resources@, keys@), contiguous_keys(keys@),
            start <= keys@.len() <= 100_000,
            start == 0 || start == keys@.len() || keys@[start as int - 1].0@ != keys@[start as int].0@,
            accepted_key_prefix(resources@, keys@, start as int),
        decreases keys@.len() - start as int,
    ))]
    while let Some((key, _)) = keys.get(start) {
        let end = key_run_end(keys, start, key);
        let group = keys.get(start..end).ok_or(PulumiError::DuplicateUrn)?;
        #[cfg(inventory_verus)]
        proof! {
            assert(0 < group@.len() <= 100_000);
            identify_key_run(keys@, start as int, end as int);
            assert(group@ == keys@.subrange(start as int, end as int));
            assert forall |i:int| 0 <= i < group@.len()
                implies (#[trigger] group@[i]).1 < resources@.len() && group@[i].0@ == (*key)@ by {
                assert(group@[i] == keys@[start as int + i]);
            }
        }
        let result = validate_key_run(resources, group, key);
        #[cfg(inventory_verus)]
        proof! { extend_key_prefix(resources@, keys@, start as int, end as int, group@, result); }
        result?;
        start = end;
    }
    #[cfg(inventory_verus)]
    proof! { conclude_key_validation(resources@, keys@); }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(end =>
    requires start < keys@.len(), key@ == keys@[start as int].0@,
    ensures start < end <= keys@.len(),
        end == keys@.len() || keys@[end as int].0@ != key@,
        forall |i:int| start <= i < end ==> (#[trigger] keys@[i]).0@ == key@,
))]
fn key_run_end(keys: &[(&str, usize)], start: usize, key: &str) -> usize {
    let mut end = start.saturating_add(1);
    #[cfg_attr(inventory_verus, verus_spec(
        invariant start < end <= keys@.len(), key@ == keys@[start as int].0@,
            forall |i:int| start <= i < end ==> (#[trigger] keys@[i]).0@ == key@,
        decreases keys@.len() - end as int,
    ))]
    while let Some((next_key, _)) = keys.get(end) {
        if *next_key != key {
            return end;
        }
        end = end.saturating_add(1);
    }
    end
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires 0 < group@.len() <= 100_000, group_sources_in_bounds(resources@, group@),
        forall |i:int| 0 <= i < group@.len() ==> (#[trigger] group@[i]).0@ == key@,
    ensures match result {
        Ok(()) => group_has_live(resources@, group@) && !group_has_duplicate_live(resources@, group@),
        Err(PulumiError::DuplicateUrn) => group_has_duplicate_live(resources@, group@),
        Err(PulumiError::IncompleteExport) => !group_has_live(resources@, group@),
        Err(_) => false,
    },
))]
fn validate_key_run(
    resources: &[ParsedResource<'_>],
    group: &[(&str, usize)],
    key: &str,
) -> Result<(), PulumiError> {
    #[cfg(inventory_verus)]
    proof! { assert(group@[0].0@ == key@); }
    match decision::urn_publication_index(group, key) {
        decision::UrnPublication::Unique(index) => {
            #[cfg(inventory_verus)]
            proof! {
                let i = choose |i:int| 0 <= i < group@.len()
                    && group@[i].0@ == key@ && group@[i].1 == index
                    && forall |j:int| 0 <= j < group@.len() && j != i ==> #[trigger] group@[j].0@ != key@;
                assert(group@.len() == 1) by {
                    if i == 0 && group@.len() > 1 {
                        assert(group@[1].0@ == key@);
                    }
                    if i != 0 {
                        assert(group@[0].0@ == key@);
                    }
                }
                assert(group@[0].1 == index && index < resources@.len());
            }
            let entry = resources.get(index).ok_or(PulumiError::DuplicateUrn)?;
            #[cfg(inventory_verus)]
            proof! { assert(group_live(resources@, group@, 0) == !entry.deleting); }
            if entry.deleting {
                Err(PulumiError::IncompleteExport)
            } else {
                Ok(())
            }
        }
        decision::UrnPublication::Duplicate => validate_urn_group(resources, group),
        decision::UrnPublication::Missing => Err(PulumiError::DuplicateUrn),
        decision::UrnPublication::TooMany => Err(PulumiError::ExportTooComplex),
    }
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn group_live(rows: Seq<ParsedResource>, group: Seq<(&str, usize)>, i: int) -> bool
        recommends 0 <= i < group.len(),
    {
        group[i].1 < rows.len() && !rows[group[i].1 as int].deleting
    }

    closed spec fn group_sources_in_bounds(rows: Seq<ParsedResource>, group: Seq<(&str, usize)>) -> bool {
        forall |i:int| 0 <= i < group.len() ==> #[trigger] group[i].1 < rows.len()
    }

    closed spec fn group_has_live(rows: Seq<ParsedResource>, group: Seq<(&str, usize)>) -> bool {
        exists |i:int| 0 <= i < group.len() && #[trigger] group_live(rows, group, i)
    }

    closed spec fn group_has_duplicate_live(rows: Seq<ParsedResource>, group: Seq<(&str, usize)>) -> bool {
        exists |i:int, j:int| 0 <= i < j < group.len()
            && #[trigger] group_live(rows, group, i) && #[trigger] group_live(rows, group, j)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == Ok(()) <==> group_sources_in_bounds(rows@, group@)
        && group_has_live(rows@, group@) && !group_has_duplicate_live(rows@, group@),
    result == Err(PulumiError::IncompleteExport) <==> group_sources_in_bounds(rows@, group@)
        && !group_has_live(rows@, group@),
    result == Err(PulumiError::DuplicateUrn) <==> !group_sources_in_bounds(rows@, group@)
        || group_has_duplicate_live(rows@, group@),
))]
fn validate_urn_group(
    rows: &[ParsedResource<'_>],
    group: &[(&str, usize)],
) -> Result<(), PulumiError> {
    let mut live = None;
    let mut position = 0_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant position <= group@.len(),
            forall |i:int| 0 <= i < position as int ==> #[trigger] group@[i].1 < rows@.len(),
            match live {
                None => forall |i:int| 0 <= i < position as int
                    ==> !#[trigger] group_live(rows@, group@, i),
                Some(found) => found < position && group_live(rows@, group@, found as int)
                    && forall |i:int| 0 <= i < position as int && i != found as int
                        ==> !#[trigger] group_live(rows@, group@, i),
            },
        decreases group@.len() - position as int,
    ))]
    while let Some((_, source)) = group.get(position) {
        let Some(row) = rows.get(*source) else {
            #[cfg(inventory_verus)]
            proof! { assert(group@[position as int].1 >= rows@.len()); }
            return Err(PulumiError::DuplicateUrn);
        };
        if row.deleting {
            position = position.saturating_add(1);
            continue;
        }
        if let Some(_found) = live {
            #[cfg(inventory_verus)]
            proof! {
                assert(group_live(rows@, group@, _found as int));
                assert(group_live(rows@, group@, position as int));
                assert(group_has_duplicate_live(rows@, group@));
            }
            return Err(PulumiError::DuplicateUrn);
        }
        live = Some(position);
        position = position.saturating_add(1);
    }
    if live.is_some() {
        Ok(())
    } else {
        Err(PulumiError::IncompleteExport)
    }
}

fn urn_head(raw: &str) -> Option<(StackParts<'_>, &str)> {
    if raw.len() > MAX_URN_LEN || has_control(raw) {
        return None;
    }
    let rest = raw.strip_prefix("urn:pulumi:")?;
    let mut parts = rest.splitn(3, "::");
    let stack = parts.next()?;
    let project = parts.next()?;
    let type_and_name = parts.next()?;
    let components_admitted = valid_segment(stack, MAX_STACK_COMPONENT_LEN)
        && valid_segment(project, MAX_STACK_COMPONENT_LEN);
    if !decision::urn_admitted(true, true, true, true, components_admitted) {
        return None;
    }
    Some((StackParts { stack, project }, type_and_name))
}

pub(crate) fn provider_reference_stack(raw: &str) -> Option<(&str, &str)> {
    let reference = provider_reference_parts(raw)?;
    let valid_type = tokens::split_provider_type_and_name(reference.tail, None).is_some();
    if !decision::provider_reference_admitted(true, valid_type, true) {
        return None;
    }
    Some((reference.stack.stack, reference.stack.project))
}

struct ProviderReferenceParts<'a> {
    urn: &'a str,
    stack: StackParts<'a>,
    tail: &'a str,
    id: &'a str,
}

fn provider_reference_parts(raw: &str) -> Option<ProviderReferenceParts<'_>> {
    if raw.len() > MAX_PROVIDER_REF_LEN {
        return None;
    }
    let (base, id) = raw.rsplit_once("::")?;
    if id.is_empty() || id.len() > MAX_RESOURCE_ID_LEN || has_control(id) {
        return None;
    }
    let (stack, tail) = urn_head(base)?;
    Some(ProviderReferenceParts {
        urn: base,
        stack,
        tail,
        id,
    })
}

fn valid_segment(value: &str, max_len: usize) -> bool {
    decision::segment_admitted(
        !value.is_empty(),
        value.len() <= max_len,
        !has_control_or_space(value),
    )
}

fn valid_resource_name(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_RESOURCE_NAME_LEN && !has_control(value)
}

pub(super) fn valid_custom_type(value: &str) -> bool {
    if value.len() > MAX_RESOURCE_TYPE_LEN || value.contains('$') {
        return false;
    }
    let mut parts = value.split(':');
    let Some(package) = parts.next() else {
        return false;
    };
    let Some(module) = parts.next() else {
        return false;
    };
    let Some(resource) = parts.next() else {
        return false;
    };
    parts.next().is_none()
        && valid_type_component(package)
        && (module.is_empty() || valid_type_component(module))
        && valid_type_component(resource)
}

fn valid_type_component(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_RESOURCE_TYPE_LEN
        && !has_control_or_space(value)
        && value
            .bytes()
            .next()
            .is_some_and(|byte| !byte.is_ascii_digit())
}

pub(super) fn valid_component_type(value: &str) -> bool {
    valid_segment(value, MAX_RESOURCE_TYPE_LEN) && !value.contains('$')
}

fn has_control(value: &str) -> bool {
    value.chars().any(char::is_control)
}

fn has_control_or_space(value: &str) -> bool {
    value
        .chars()
        .any(|character| character.is_control() || character.is_whitespace())
}

#[cfg(test)]
mod parent_and_provider_tests {
    use super::{PulumiError, PulumiProviderReference, parse_pulumi_export};
    use crate::iac::declared_config::{
        DeclaredConfigPreviewError, DeclaredConfigPreviewInput, preview_declared_configurations,
    };
    use serde_json::{Value, json};

    fn export_bytes(rows: &[Value]) -> String {
        json!({"version": 3, "deployment": {"resources": rows}}).to_string()
    }

    fn assert_rejected(rows: &[Value], expected: PulumiError) {
        let export = export_bytes(rows);
        assert_eq!(parse_pulumi_export(export.as_bytes()), Err(expected));
        assert!(matches!(
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(export.as_bytes())),
            Err(DeclaredConfigPreviewError::Pulumi(error)) if error == expected
        ));
    }

    fn assert_preview_has_topic(bytes: &[u8], urn: &str) {
        let preview = preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(bytes));
        assert!(preview.is_ok_and(|rows| rows.iter().any(|row| {
            row.declaration_id() == urn && row.configuration().resource_type() == "aws::Topic"
        })));
    }

    fn assert_live_order(rows: &[Value], expected: &[&str]) {
        let bytes = export_bytes(rows);
        assert!(parse_pulumi_export(bytes.as_bytes()).is_ok_and(|export| {
            export
                .declarations()
                .map(|row| row.urn().key())
                .eq(expected.iter().copied())
        }));
        let preview =
            preview_declared_configurations(DeclaredConfigPreviewInput::Pulumi(bytes.as_bytes()));
        assert!(preview.is_ok_and(|item_rows| {
            item_rows
                .iter()
                .map(|row| row.declaration_id())
                .eq(expected.iter().copied())
        }));
    }

    #[test]
    fn dependency_lists_validate_references_without_requiring_local_targets() {
        const FIRST: &str = "urn:pulumi:s::p::aws::Topic::first";
        const TOPIC: &str = "urn:pulumi:s::p::aws::Topic::topic";
        const ABSENT: &str = "urn:pulumi:s::p::Group:Parent$aws:topic:Topic::unlisted";
        for (list, error) in [
            (json!([ABSENT]), None),
            (json!([]), None),
            (json!(null), Some(PulumiError::InvalidResource)),
            (json!([ABSENT, false]), Some(PulumiError::InvalidResource)),
            (
                json!(["urn:pulumi:s::p::aws:topic:Topic::"]),
                Some(PulumiError::InvalidUrn),
            ),
            (
                json!(["urn:pulumi:other::p::aws::Topic::external"]),
                Some(PulumiError::InconsistentStack),
            ),
            (
                json!(["urn:pulumi:s::other::aws::Topic::external"]),
                Some(PulumiError::InconsistentStack),
            ),
        ] {
            for (dependencies, property_dependencies) in
                [(&list, &json!({})), (&json!([]), &json!({"input": list}))]
            {
                let rows = [
                    json!({"urn": FIRST, "type": "aws::Topic"}),
                    json!({"urn": TOPIC, "type": "aws::Topic", "inputs": {"input": true},
                        "dependencies": dependencies, "propertyDependencies": property_dependencies}),
                ];
                match error {
                    Some(present_error) => assert_rejected(&rows, present_error),
                    None => assert_live_order(&rows, &[FIRST, TOPIC]),
                }
            }
        }
    }

    #[test]
    fn inputs_must_be_an_object_when_present() {
        const TOPIC: &str = "urn:pulumi:s::p::aws::Topic::topic";
        let missing = json!({"urn": TOPIC, "type": "aws::Topic"});
        assert_live_order(&[missing], &[TOPIC]);
        for inputs in [
            Value::Null,
            json!(true),
            json!([]),
            json!("value"),
            json!(7),
        ] {
            assert_rejected(
                &[json!({"urn": TOPIC, "type": "aws::Topic", "inputs": inputs})],
                PulumiError::InvalidResource,
            );
        }
        let nested = json!({"urn": TOPIC, "type": "aws::Topic", "inputs": {"value": [null, true]}});
        assert_live_order(&[nested], &[TOPIC]);
    }

    #[test]
    fn duplicate_dependency_edges_and_retired_back_edges_do_not_create_live_cycles() {
        const FIRST: &str = "urn:pulumi:s::p::aws::Topic::first";
        const SECOND: &str = "urn:pulumi:s::p::aws::Topic::second";
        let first = json!({"urn": FIRST, "type": "aws::Topic", "dependencies": [SECOND, SECOND],
            "propertyDependencies": {"input": [SECOND]}});
        let second = json!({"urn": SECOND, "type": "aws::Topic"});
        let retired = json!({"urn": SECOND, "type": "aws::Topic", "delete": true,
            "propertyDependencies": {"input": [FIRST]}});
        let mut rows = [first, retired, second];
        for order in [[FIRST, SECOND], [SECOND, FIRST]] {
            assert_live_order(&rows, &order);
            rows.reverse();
        }
    }

    #[test]
    fn dependency_self_references_reject_in_both_fields() {
        const TOPIC: &str = "urn:pulumi:s::p::aws::Topic::topic";
        for row in [
            json!({"urn": TOPIC, "type": "aws::Topic", "dependencies": [TOPIC]}),
            json!({"urn": TOPIC, "type": "aws::Topic", "propertyDependencies": {"input": [TOPIC]}}),
        ] {
            assert_rejected(&[row], PulumiError::InvalidResource);
        }
    }

    #[test]
    fn dependencies_join_parent_and_provider_edges_in_cycle_validation() {
        const GROUP: &str = "urn:pulumi:s::p::Group::parent";
        const PROVIDER: &str = "urn:pulumi:s::p::Group$pulumi:providers:aws::provider";
        const TOPIC: &str = "urn:pulumi:s::p::aws::Topic::topic";
        let group = json!({"urn": GROUP, "type": "Group", "custom": false});
        let cyclic_group = json!({"urn": GROUP, "type": "Group", "custom": false,
            "propertyDependencies": {"input": [TOPIC]}});
        let provider =
            json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "id", "parent": GROUP});
        let topic =
            json!({"urn": TOPIC, "type": "aws::Topic", "provider": format!("{PROVIDER}::id")});
        let mut valid = [group, provider.clone(), topic.clone()];
        let mut cyclic = [cyclic_group, provider, topic];
        for order in [[GROUP, PROVIDER, TOPIC], [TOPIC, PROVIDER, GROUP]] {
            assert_live_order(&valid, &order);
            assert_rejected(&cyclic, PulumiError::InvalidResource);
            valid.reverse();
            cyclic.reverse();
        }
    }

    #[test]
    fn direct_and_property_dependencies_share_cycle_validation() {
        const FIRST: &str = "urn:pulumi:s::p::aws::Topic::first";
        const SECOND: &str = "urn:pulumi:s::p::aws::Topic::second";
        let first = json!({"urn": FIRST, "type": "aws::Topic", "dependencies": [SECOND]});
        let second = json!({"urn": SECOND, "type": "aws::Topic"});
        let back_edge = json!({"urn": SECOND, "type": "aws::Topic",
            "propertyDependencies": {"input": [FIRST]}});
        let mut dag = [first.clone(), second];
        let mut cycle = [first, back_edge];
        for order in [[FIRST, SECOND], [SECOND, FIRST]] {
            assert_live_order(&dag, &order);
            assert_rejected(&cycle, PulumiError::InvalidResource);
            dag.reverse();
            cycle.reverse();
        }
    }

    #[test]
    fn replace_with_uses_live_targets_and_joins_dependency_cycles() {
        const FIRST: &str = "urn:pulumi:s::p::aws::Topic::first";
        const SECOND: &str = "urn:pulumi:s::p::aws::Topic::second";
        let first = json!({"urn": FIRST, "type": "aws::Topic", "replaceWith": [SECOND]});
        let second = json!({"urn": SECOND, "type": "aws::Topic"});
        let retired = json!({"urn": SECOND, "type": "aws::Topic", "delete": true,
            "replaceWith": [FIRST]});
        let back_edge = json!({"urn": SECOND, "type": "aws::Topic", "dependencies": [FIRST]});
        let replacement_back_edge = json!({
            "urn": SECOND,
            "type": "aws::Topic",
            "replaceWith": [FIRST],
        });
        let self_replacement = json!({
            "urn": FIRST,
            "type": "aws::Topic",
            "replaceWith": [FIRST],
        });
        assert_rejected(&[first.clone(), retired.clone()], PulumiError::InvalidUrn);
        assert_rejected(
            std::slice::from_ref(&self_replacement),
            PulumiError::InvalidResource,
        );
        let mut dag = [first.clone(), retired, second];
        let mut cycle = [first.clone(), back_edge];
        let mut replacement_cycle = [first, replacement_back_edge];
        for order in [[FIRST, SECOND], [SECOND, FIRST]] {
            assert_live_order(&dag, &order);
            assert_rejected(&cycle, PulumiError::InvalidResource);
            assert_rejected(&replacement_cycle, PulumiError::InvalidResource);
            dag.reverse();
            cycle.reverse();
            replacement_cycle.reverse();
        }
    }

    #[test]
    fn replace_with_requires_a_same_stack_urn_list() {
        const URN: &str = "urn:pulumi:s::p::aws::Topic::source";
        for (list, error) in [
            (Value::Null, PulumiError::InvalidResource),
            (json!({}), PulumiError::InvalidResource),
            (json!([false]), PulumiError::InvalidResource),
            (json!(["not-a-urn"]), PulumiError::InvalidUrn),
            (
                json!(["urn:pulumi:other::p::aws::Topic::target"]),
                PulumiError::InconsistentStack,
            ),
        ] {
            let row = json!({"urn": URN, "type": "aws::Topic", "replaceWith": list});
            assert_rejected(&[row], error);
        }
        let empty = json!({"urn": URN, "type": "aws::Topic", "replaceWith": []});
        assert_live_order(&[empty], &[URN]);
    }

    #[test]
    fn explicit_parent_cannot_dangle() {
        const PARENT: &str = "urn:pulumi:s::p::Group::parent";
        const CHILD: &str = "urn:pulumi:s::p::Group$aws::Topic::child";
        let child = json!({"urn": CHILD, "type": "aws::Topic", "parent": PARENT});
        assert_rejected(std::slice::from_ref(&child), PulumiError::InvalidType);
        let retired = json!({"urn": PARENT, "type": "Group", "custom": false, "delete": true});
        assert_rejected(&[child.clone(), retired], PulumiError::InvalidType);
        let parent = json!({"urn": PARENT, "type": "Group", "custom": false});
        assert_live_order(&[child, parent], &[CHILD, PARENT]);
    }

    #[test]
    fn dependency_type_evidence_must_validate_the_matching_row() {
        const TARGET: &str = "urn:pulumi:s::p::Group:sub:part:Alias::target";
        const CONSUMER: &str = "urn:pulumi:s::p::aws::Topic::consumer";
        let consumer = json!({"urn": CONSUMER, "type": "aws::Topic",
            "dependencies": [TARGET]});
        let target = json!({"urn": TARGET, "type": "Group:sub:part:Alias", "custom": false});
        let spoof = json!({"urn": TARGET, "type": "Group:sub:part:Other", "custom": false});
        assert_live_order(&[consumer.clone(), target], &[CONSUMER, TARGET]);
        assert_rejected(&[consumer, spoof], PulumiError::InvalidUrn);
    }

    #[test]
    fn init_errors_on_retired_rows_prevent_publication() {
        const URN: &str = "urn:pulumi:s::p::aws::Topic::topic";
        let live = json!({"urn": URN, "type": "aws::Topic", "inputs": {"name": "live"}});
        let retired = |errors| json!({"urn": URN, "type": "aws::Topic", "delete": true, "initErrors": errors});
        assert_live_order(&[retired(json!([])), live.clone()], &[URN]);
        assert_rejected(
            &[retired(json!(["failed"])), live.clone()],
            PulumiError::IncompleteExport,
        );
        assert_rejected(&[retired(json!({})), live], PulumiError::InvalidResource);
    }

    #[test]
    fn live_provider_cycles_reject_in_either_row_order() {
        const A: &str = "urn:pulumi:s::p::pulumi:providers:aws::a";
        const B: &str = "urn:pulumi:s::p::pulumi:providers:aws::b";
        let a_ref = format!("{A}::id");
        let b_ref = format!("{B}::id");
        let a = json!({"urn": A, "type": "pulumi:providers:aws", "id": "id", "provider": b_ref});
        let b = json!({"urn": B, "type": "pulumi:providers:aws", "id": "id"});
        let retired_b = json!({"urn": B, "type": "pulumi:providers:aws", "id": "old",
            "delete": true, "provider": a_ref});
        let cyclic_b =
            json!({"urn": B, "type": "pulumi:providers:aws", "id": "id", "provider": a_ref});
        let self_bound =
            json!({"urn": A, "type": "pulumi:providers:aws", "id": "id", "provider": a_ref});
        let mut valid = [a.clone(), b, retired_b];
        let mut cyclic = [a, cyclic_b];
        for order in [[A, B], [B, A]] {
            assert_live_order(&valid, &order);
            assert_rejected(&cyclic, PulumiError::InvalidProvider);
            assert_rejected(
                std::slice::from_ref(&self_bound),
                PulumiError::InvalidProvider,
            );
            valid.reverse();
            cyclic.reverse();
        }
    }

    #[test]
    fn provider_and_parent_edges_are_checked_together() {
        const GROUP: &str = "urn:pulumi:s::p::Group::parent";
        const PROVIDER: &str = "urn:pulumi:s::p::Group$pulumi:providers:aws::child";
        const TOPIC: &str = "urn:pulumi:s::p::Group$aws::Topic::topic";
        let reference = format!("{PROVIDER}::id");
        let group = json!({"urn": GROUP, "type": "Group", "custom": false});
        let cyclic_group =
            json!({"urn": GROUP, "type": "Group", "custom": false, "provider": reference});
        let provider =
            json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "id", "parent": GROUP});
        let topic = json!({"urn": TOPIC, "type": "aws::Topic", "parent": GROUP,
            "provider": reference, "dependencies": [GROUP]});
        let mut valid = [group, provider.clone(), topic.clone()];
        let mut cyclic = [cyclic_group, provider, topic];
        for order in [[GROUP, PROVIDER, TOPIC], [TOPIC, PROVIDER, GROUP]] {
            assert_live_order(&valid, &order);
            assert_rejected(&cyclic, PulumiError::InvalidProvider);
            valid.reverse();
            cyclic.reverse();
        }
    }

    #[test]
    fn explicit_parent_requires_exact_qualifier_except_for_a_stack_root() {
        const GROUP: &str = "urn:pulumi:dev::proj::Group::p";
        const ROOT: &str = "urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev";
        const UNQUALIFIED: &str = "urn:pulumi:dev::proj::aws::Topic::name";
        const QUALIFIED: &str = "urn:pulumi:dev::proj::Group$aws::Topic::name";
        const ROOT_CHILD: &str = "urn:pulumi:dev::proj::aws::Topic::name$blue";
        for (parent, parent_type, child, wrong_child) in [
            (GROUP, "Group", QUALIFIED, UNQUALIFIED),
            (ROOT, "pulumi:pulumi:Stack", ROOT_CHILD, QUALIFIED),
        ] {
            let parent_row = json!({"urn": parent, "type": parent_type, "custom": false});
            let child_row = json!({"urn": child, "type": "aws::Topic", "parent": parent});
            let wrong_row = json!({"urn": wrong_child, "type": "aws::Topic", "parent": parent});
            let mut rows = [child_row, parent_row.clone()];
            let mut wrong_rows = [wrong_row, parent_row];
            for _ in 0..2 {
                let bytes = export_bytes(&rows);
                let export = parse_pulumi_export(bytes.as_bytes());
                assert_eq!(
                    export.as_ref().map(|item_export| {
                        item_export.by_urn(child).map(|row| row.resource_type())
                    }),
                    Ok(Some("aws::Topic")),
                );
                assert_preview_has_topic(bytes.as_bytes(), child);
                assert_rejected(&wrong_rows, PulumiError::InvalidUrn);
                rows.swap(0, 1);
                wrong_rows.swap(0, 1);
            }
        }
    }

    #[test]
    fn nested_stack_typed_parent_is_not_the_stack_root() {
        const ROOT: &str = "urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev";
        const NESTED: &str = "urn:pulumi:dev::proj::pulumi:pulumi:Stack::nested";
        const CHILD: &str = "urn:pulumi:dev::proj::pulumi:pulumi:Stack$aws::Topic::name";
        let nested = json!({"urn": NESTED, "type": "pulumi:pulumi:Stack", "custom": false,
            "parent": ROOT});
        let mut rows = [
            json!({"urn": CHILD, "type": "aws::Topic", "parent": NESTED}),
            nested,
            json!({"urn": ROOT, "type": "pulumi:pulumi:Stack", "custom": false}),
        ];
        for _ in 0..2 {
            let bytes = export_bytes(&rows);
            assert_preview_has_topic(bytes.as_bytes(), CHILD);
            rows.swap(0, 2);
        }
        let [_, next_nested, root] = rows;
        let child = json!({"urn": "urn:pulumi:dev::proj::aws::Topic::name", "type": "aws::Topic",
            "parent": NESTED});
        assert_rejected(&[child, next_nested, root], PulumiError::InvalidUrn);
    }

    #[test]
    fn component_row_cannot_be_reinterpreted_as_a_provider() {
        const CONSUMER: &str = "urn:pulumi:dev::proj::aws::Topic::b";
        for (base, component_type, external) in [
            (
                "urn:pulumi:dev::proj::pulumi:providers:aws::west$blue",
                "pulumi:providers:aws",
                true,
            ),
            (
                "urn:pulumi:dev::proj::Group$pulumi:providers:aws::Component::west",
                "pulumi:providers:aws::Component",
                false,
            ),
        ] {
            let reference = format!("{base}::provider-id");
            let component = json!({"urn": base, "type": component_type, "custom": false,
                "id": "provider-id"});
            let bytes = export_bytes(std::slice::from_ref(&component));
            assert!(parse_pulumi_export(bytes.as_bytes()).is_ok_and(|export| {
                export.by_urn(base).map(|row| row.resource_type()) == Some(component_type)
            }));
            let consumer = json!({"urn": CONSUMER, "type": "aws::Topic", "provider": reference});
            if external {
                let next_bytes = export_bytes(std::slice::from_ref(&consumer));
                assert_preview_has_topic(next_bytes.as_bytes(), CONSUMER);
            } else {
                assert_rejected(
                    std::slice::from_ref(&consumer),
                    PulumiError::InvalidProvider,
                );
            }
            assert_rejected(&[consumer, component], PulumiError::InvalidProvider);
        }
    }

    #[test]
    fn nested_provider_reference_requires_a_live_parent() {
        const CONSUMER: &str = "urn:pulumi:dev::proj::aws::Topic::b";
        const PROVIDER: &str = "urn:pulumi:dev::proj::Group$pulumi:providers:aws::west";
        let consumer = json!({"urn": CONSUMER, "type": "aws::Topic",
            "provider": "urn:pulumi:dev::proj::Group$pulumi:providers:aws::west::id"});
        assert_rejected(
            std::slice::from_ref(&consumer),
            PulumiError::InvalidProvider,
        );
        let provider = json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "id"});
        let mut rows = [consumer, provider];
        assert_rejected(&rows, PulumiError::InvalidProvider);
        rows.reverse();
        assert_rejected(&rows, PulumiError::InvalidProvider);
    }

    fn assert_replacement_bindings(base: &str, parent: Option<&str>, reverse: bool) {
        const CONSUMER: &str = "urn:pulumi:dev::proj::aws::Topic::b";
        const GROUP: &str = "urn:pulumi:dev::proj::Group::p";
        for (include_live, live_id, reference_id, retired_id, admitted) in [
            (true, Some("current"), "current", None, true),
            (true, Some("current"), "old", None, false),
            (true, None, "old", None, false),
            (false, None, "old", None, false),
            (true, Some("current"), "current", Some("old"), true),
            (true, Some("current"), "old", Some("old"), false),
            (true, Some("current"), "current", Some("current"), false),
            (true, Some("current"), "current", Some("unrelated"), false),
        ] {
            let reference = format!("{base}::{reference_id}");
            let mut rows = vec![
                json!({"urn": CONSUMER, "type": "aws::Topic", "provider": reference}),
                json!({"urn": GROUP, "type": "Group", "custom": false}),
                json!({"urn": base, "type": "pulumi:providers:aws", "parent": parent,
                    "id": "old", "delete": true}),
            ];
            if include_live {
                rows.push(
                    json!({"urn": base, "type": "pulumi:providers:aws", "parent": parent,
                    "id": live_id}),
                );
            }
            if let Some(present_retired_id) = retired_id {
                rows.push(
                    json!({"urn": CONSUMER, "type": "aws::Topic", "delete": true,
                    "provider": format!("{base}::{present_retired_id}")}),
                );
                rows.push(
                    json!({"urn": "urn:pulumi:dev::proj::pulumi:providers:aws::east",
                    "type": "pulumi:providers:aws", "id": "unrelated"}),
                );
            }
            if reverse {
                rows.reverse();
            }
            if !admitted {
                assert_rejected(&rows, PulumiError::InvalidProvider);
                continue;
            }
            let bytes = export_bytes(&rows);
            assert!(parse_pulumi_export(bytes.as_bytes()).is_ok_and(|export| {
                export.by_urn(base).and_then(|provider| provider.id()) == Some("current")
                    && export
                        .by_urn(CONSUMER)
                        .and_then(|consumer| consumer.provider())
                        .map(PulumiProviderReference::as_str)
                        == Some(reference.as_str())
            }));
            assert_preview_has_topic(bytes.as_bytes(), CONSUMER);
        }
    }

    #[test]
    fn provider_bindings_reject_removed_and_stale_ids_in_either_row_order() {
        for (base, parent) in [
            ("urn:pulumi:dev::proj::pulumi:providers:aws::west", None),
            (
                "urn:pulumi:dev::proj::Group$pulumi:providers:aws:::west",
                Some("urn:pulumi:dev::proj::Group::p"),
            ),
        ] {
            assert_replacement_bindings(base, parent, false);
            assert_replacement_bindings(base, parent, true);
        }
    }

    #[test]
    fn retiring_consumer_binds_to_the_retired_provider_instance() {
        const PROVIDER: &str = "urn:pulumi:dev::proj::pulumi:providers:aws::west";
        const CONSUMER: &str = "urn:pulumi:dev::proj::aws::Topic::b";
        let live_reference = format!("{PROVIDER}::current");
        let retired_reference = format!("{PROVIDER}::old");
        let mut rows = [
            json!({"urn": CONSUMER, "type": "aws::Topic", "provider": &live_reference}),
            json!({"urn": CONSUMER, "type": "aws::Topic", "delete": true,
                "provider": &retired_reference}),
            json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "old", "delete": true}),
            json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "current"}),
        ];
        for _ in 0..2 {
            let bytes = export_bytes(&rows);
            assert!(parse_pulumi_export(bytes.as_bytes()).is_ok_and(|export| {
                export.by_urn(PROVIDER).and_then(|provider| provider.id()) == Some("current")
                    && export
                        .by_urn(CONSUMER)
                        .and_then(|consumer| consumer.provider())
                        .map(PulumiProviderReference::as_str)
                        == Some(live_reference.as_str())
            }));
            assert_preview_has_topic(bytes.as_bytes(), CONSUMER);
            rows.reverse();
        }
        rows[2] =
            json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "other", "delete": true});
        assert_rejected(&rows, PulumiError::InvalidProvider);

        let mut same_id_rows = [
            json!({"urn": CONSUMER, "type": "aws::Topic", "provider": &live_reference}),
            json!({"urn": CONSUMER, "type": "aws::Topic", "delete": true,
                "provider": &live_reference}),
            json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "current", "delete": true}),
            json!({"urn": PROVIDER, "type": "pulumi:providers:aws", "id": "current"}),
        ];
        for _ in 0..2 {
            let bytes = export_bytes(&same_id_rows);
            assert_preview_has_topic(bytes.as_bytes(), CONSUMER);
            same_id_rows.reverse();
        }
    }

    #[test]
    fn ambiguous_provider_reference_requires_validated_provider_row() {
        const CONSUMER: &str = "urn:pulumi:dev::proj::aws::Topic::b";
        const COMPONENT: &str = "urn:pulumi:dev::proj::app::Component::p";
        const ROOT: &str = "urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev";
        for base in [
            "urn:pulumi:dev::proj::app::Component$pulumi:providers:aws::west",
            "urn:pulumi:dev::proj::app::Component$pulumi:providers:aws:::west",
        ] {
            let reference = format!("{base}::provider-id");
            assert_eq!(
                PulumiProviderReference::parse(&reference),
                Err(PulumiError::InvalidProvider),
            );
            let consumer = json!({"urn": CONSUMER, "type": "aws::Topic", "provider": reference});
            let component = json!({"urn": COMPONENT, "type": "app::Component", "custom": false});
            let provider = json!({"urn": base, "type": "pulumi:providers:aws", "parent": COMPONENT,
                "id": "provider-id", "custom": true});
            let mut rows = [consumer.clone(), component, provider];
            for _ in 0..2 {
                let bytes = export_bytes(&rows);
                let export = parse_pulumi_export(bytes.as_bytes());
                assert_eq!(
                    export.as_ref().map(|item_export| {
                        item_export
                            .by_urn(CONSUMER)
                            .and_then(|row| row.provider())
                            .map(PulumiProviderReference::as_str)
                    }),
                    Ok(Some(reference.as_str())),
                );
                assert_preview_has_topic(bytes.as_bytes(), CONSUMER);
                rows.reverse();
            }
            assert_rejected(&[consumer.clone()], PulumiError::InvalidProvider);
            assert_rejected(
                &[
                    json!({"urn": ROOT, "type": "pulumi:pulumi:Stack", "custom": false}),
                    json!({"urn": base, "type": "app", "custom": false, "parent": ROOT}),
                    consumer,
                ],
                PulumiError::InvalidProvider,
            );
        }
    }
}

#[cfg(kani)]
mod production_grammar_proofs {
    use super::{PulumiError, PulumiProviderReference, PulumiUrn, parse_pulumi_export};

    #[kani::proof]
    #[kani::unwind(320)]
    fn production_parser_requires_the_live_provider_id() {
        const PROVIDER: &str = "urn:pulumi:s::p::pulumi:providers:aws::west";
        const CONSUMER: &str = "urn:pulumi:s::p::aws::Topic::b";
        const MATCHING: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:s::p::aws::Topic::b","type":"aws::Topic","provider":"urn:pulumi:s::p::pulumi:providers:aws::west::id"},{"urn":"urn:pulumi:s::p::pulumi:providers:aws::west","type":"pulumi:providers:aws","id":"id"}]}}"#;
        const STALE: &[u8] = br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:s::p::aws::Topic::b","type":"aws::Topic","provider":"urn:pulumi:s::p::pulumi:providers:aws::west::old"},{"urn":"urn:pulumi:s::p::pulumi:providers:aws::west","type":"pulumi:providers:aws","id":"id"}]}}"#;
        let stale: bool = kani::any();
        let result = parse_pulumi_export(if stale { STALE } else { MATCHING });
        if stale {
            assert_eq!(result, Err(PulumiError::InvalidProvider));
            kani::cover!(result == Err(PulumiError::InvalidProvider));
        } else {
            let published = result.is_ok_and(|export| {
                export
                    .by_urn(PROVIDER)
                    .map(|provider| (provider.resource_type(), provider.id()))
                    == Some(("pulumi:providers:aws", Some("id")))
                    && export
                        .by_urn(CONSUMER)
                        .and_then(|consumer| consumer.provider())
                        .map(PulumiProviderReference::as_str)
                        == Some("urn:pulumi:s::p::pulumi:providers:aws::west::id")
            });
            assert!(published);
            kani::cover!(published);
        }
    }

    #[kani::proof]
    #[kani::unwind(128)]
    fn production_parser_accepts_bare_components_and_rejects_missing_names() {
        const BARE_URN: &str = "urn:pulumi:dev::proj::1local_component::b";
        let parsed = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::1local_component::b","type":"1local_component","custom":false}]}}"#,
        );
        assert!(parsed.is_ok());
        let Ok(export) = parsed else {
            return;
        };
        assert_eq!(export.resources().len(), 1);
        assert_eq!(
            export
                .by_urn(BARE_URN)
                .map(|resource| resource.resource_type()),
            Some("1local_component")
        );
        assert!(PulumiUrn::parse(BARE_URN).is_ok());
        kani::cover!(
            export.by_urn(BARE_URN).is_some(),
            "bare component is published"
        );

        let missing_name = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::app::Group::","type":"app::Group","custom":false}]}}"#,
        );
        assert_eq!(missing_name, Err(PulumiError::InvalidUrn));
        kani::cover!(
            missing_name == Err(PulumiError::InvalidUrn),
            "component with missing logical name is rejected"
        );

        let invalid_custom_type = parse_pulumi_export(
            br#"{"version":3,"deployment":{"resources":[{"urn":"urn:pulumi:dev::proj::1local_component::b","type":"1local_component","custom":true}]}}"#,
        );
        assert_eq!(invalid_custom_type, Err(PulumiError::InvalidType));
        kani::cover!(
            invalid_custom_type == Err(PulumiError::InvalidType),
            "bare component grammar does not relax custom resource types"
        );
    }
}
