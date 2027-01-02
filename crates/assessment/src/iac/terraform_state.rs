use super::terraform_coverage::preflight::{Map, Value, inspect};
use super::terraform_coverage::{MAX_STATE_BYTES, MAX_STATE_INSTANCES};
use std::borrow::Cow;

mod checks;
mod decision;
mod number;
mod provider;

mod outputs {
    include!("terraform_state/outputs.rs");

    pub(super) fn valid_typed_index_key(fields: &Map<'_>) -> bool {
        if fields.len() != 2 {
            return false;
        }
        match (fields.get("type"), fields.get("value")) {
            (Some(Value::String(kind)), Some(value)) => match (kind.as_ref(), value) {
                ("string", Value::String(_)) | ("bool", Value::Boolean) => true,
                ("number", Value::Number(token) | Value::String(token)) => valid_cty_number(token),
                _ => false,
            },
            (
                Some(descriptor @ Value::Array(_)),
                Some(value @ (Value::Array(_) | Value::Object(_))),
            ) => matches_descriptor(descriptor, value, MAX_DEPTH),
            _ => false,
        }
    }
}

use decision::{
    InstanceAddressParts, InstanceKey, InstanceSelector, PreparedState, RetainedResources,
};
pub use decision::{TfMode, TfStateError};
pub(super) use provider::valid_hcl_identifier;
use provider::{canonicalize_module, declared_address_matches, parse_provider, quote_key};

#[cfg(test)]
mod deposed_tests;

#[cfg(kani)]
mod proofs;

const MAX_ID: usize = 1024;
const MAX_LINEAGE: usize = 1024;
const MAX_TOKEN: usize = 256;
const MAX_DECIMAL_INDEX_DIGITS: usize = 20;
const MAX_RETAINED_IDENTITY_BYTES: usize = MAX_STATE_BYTES;

#[cfg(kani)]
mod adjacent_resource_proof {
    use super::{TfCapturedState, TfInstanceKey, TfMode, TfResourceLookup};

    #[kani::proof]
    #[kani::unwind(512)]
    fn real_parser_retains_adjacent_managed_and_data_instances_distinctly() {
        let bytes = br#"{"version":4,"serial":8,"lineage":"L","resources":[{"mode":"managed","type":"aws_bucket","name":"managed","provider":"hashicorp/aws","instances":[{"index_key":0,"attributes":{"id":"managed-id"}}]},{"mode":"data","type":"aws_bucket","name":"lookup","provider":"hashicorp/aws","instances":[{"index_key":"west","attributes":{"id":"data-id"}}]}]}"#;
        let parsed = TfCapturedState::parse(bytes);
        let retained = parsed.as_ref().is_ok_and(|capture| {
            let state = capture.state();
            state.version() == 4
                && state.serial() == 8
                && state.lineage().as_str() == "L"
                && matches!(state.resources(), [managed, data]
                    if managed.address().as_str() == "aws_bucket.managed[0]"
                        && managed.provider().as_str() == "hashicorp/aws"
                        && managed.resource_type().as_str() == "aws_bucket"
                        && managed.mode() == TfMode::Managed
                        && matches!(managed.instance_key(), Some(TfInstanceKey::Index(0)))
                        && managed.id().map(String::as_str) == Some("managed-id")
                        && data.address().as_str() == "data.aws_bucket.lookup[\"west\"]"
                        && data.provider().as_str() == "hashicorp/aws"
                        && data.resource_type().as_str() == "aws_bucket"
                        && data.mode() == TfMode::DataSource
                        && matches!(data.instance_key(), Some(TfInstanceKey::Key(key)) if key.as_str() == "west")
                        && data.id().map(String::as_str) == Some("data-id")
                        && capture.lookup_resource(managed.address())
                            == TfResourceLookup::Managed(managed)
                        && capture.lookup_resource(data.address())
                            == TfResourceLookup::DataSource(data))
        });
        kani::cover!(
            retained,
            "adjacent managed and data instances are both retained and classified exactly"
        );
        assert!(retained);
    }
}

pub type TfInstanceKey = decision::InstanceKey<String>;
pub type TfResource = decision::ResourceIdentity<String, DeposedKey>;
pub type TfState = decision::PublishedState<String, String, DeposedKey>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeposedKey(String);

impl DeposedKey {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == self.0@))]
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DeposedKey {
    type Error = TfStateError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if valid_deposed_key(&value) {
            Ok(Self(value))
        } else {
            Err(TfStateError::InvalidIdentity)
        }
    }
}

impl std::ops::Deref for DeposedKey {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.as_str()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TfCapturedState {
    state: TfState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TfResourceLookup<'a> {
    Managed(&'a TfResource),
    DataSource(&'a TfResource),
    Absent,
}

impl TfCapturedState {
    pub fn parse(bytes: &[u8]) -> Result<Self, TfStateError> {
        parse_tf_state(bytes).map(|state| Self { state })
    }

    pub(super) fn parse_after_preflight(root: Value<'_>) -> Result<Self, TfStateError> {
        parse_tf_state_after_preflight(root).map(|state| Self { state })
    }

    #[must_use]
    pub fn lookup_resource(&self, address: &str) -> TfResourceLookup<'_> {
        let found = self
            .state
            .resources
            .iter()
            .find(|resource| resource.address == address && resource.deposed.is_none());
        let managed = found.is_some_and(|resource| resource.mode == TfMode::Managed);
        match decision::lookup_state(found, managed) {
            decision::Lookup::Absent => TfResourceLookup::Absent,
            decision::Lookup::Managed(resource) => TfResourceLookup::Managed(resource),
            decision::Lookup::DataSource(resource) => TfResourceLookup::DataSource(resource),
        }
    }

    #[must_use]
    pub fn state(&self) -> &TfState {
        &self.state
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
struct ValidatedBase<'a> {
    mode: TfMode,
    resource_type: &'a str,
    base_address: String,
}

fn copy_string(value: &str) -> Result<String, TfStateError> {
    let mut output = String::new();
    output
        .try_reserve(value.len())
        .map_err(|_| TfStateError::InvalidIdentity)?;
    output.push_str(value);
    Ok(output)
}

fn own_string(value: Cow<'_, str>) -> Result<String, TfStateError> {
    match value {
        Cow::Borrowed(borrowed_value) => copy_string(borrowed_value),
        Cow::Owned(owned_value) => Ok(owned_value),
    }
}

pub fn parse_tf_state(bytes: &[u8]) -> Result<TfState, TfStateError> {
    let root = decision::require_decoded(inspect(bytes))?;
    parse_tf_state_after_preflight(root)
}

fn parse_tf_state_after_preflight(root: Value<'_>) -> Result<TfState, TfStateError> {
    decision::publish_decoded_state(prepare_tf_state(root))
}

fn prepare_tf_state(
    root: Value<'_>,
) -> Result<PreparedState<String, String, DeposedKey>, TfStateError> {
    let Value::Object(mut object) = root else {
        return Err(TfStateError::MalformedState);
    };
    let lineage = match object.remove("lineage") {
        Some(Value::String(value)) => Some(value),
        _ => None,
    };
    let (header, inner_lineage) = decision::capture_header(
        object.get("version").and_then(Value::as_u64),
        object.get("serial").and_then(Value::as_u64),
        lineage,
    )?;
    validate_lineage(inner_lineage.as_ref())?;
    let resolved_lineage = own_string(inner_lineage)?;
    if !checks::valid_version(object.get("terraform_version")) {
        return Err(TfStateError::MalformedState);
    }
    if object.remove("outputs").is_some_and(|value| {
        value
            .as_object()
            .is_none_or(|fields| !outputs::valid_outputs(fields))
    }) {
        return Err(TfStateError::MalformedState);
    }
    if object
        .remove("check_results")
        .is_some_and(|value| !checks::valid_check_results(&value))
    {
        return Err(TfStateError::MalformedState);
    }
    let raw_resources = object
        .get("resources")
        .and_then(Value::as_array)
        .ok_or(TfStateError::MalformedState)?;
    let resources = collect_resources(raw_resources, resolved_lineage.len())?;
    Ok(decision::prepare_decoded_state(
        header,
        resolved_lineage,
        resources,
    ))
}

fn collect_resources(
    raw_resources: &[Value<'_>],
    mut retained_identity_bytes: usize,
) -> Result<RetainedResources<String, DeposedKey>, TfStateError> {
    let count = raw_resources.iter().try_fold(0usize, |total, resource| {
        let instances = resource
            .as_object()
            .and_then(|object| object.get("instances"))
            .and_then(Value::as_array)
            .map_or(0, <[_]>::len);
        total
            .checked_add(instances)
            .filter(|&count| count <= MAX_STATE_INSTANCES)
            .ok_or(TfStateError::InvalidIdentity)
    })?;
    let mut resources = Vec::new();
    resources
        .try_reserve_exact(count)
        .map_err(|_| TfStateError::InvalidIdentity)?;
    for raw_resource in raw_resources {
        append_resource(raw_resource, &mut resources, &mut retained_identity_bytes)?;
    }
    let unique = addresses_unique(&resources);
    decision::retain_resources(count, unique, resources)
}

fn validate_instance_fields(instance_object: &Map<'_>) -> Result<(), TfStateError> {
    validate_schema_version(instance_object)?;
    if !checks::valid_instance_wire(instance_object) {
        return Err(TfStateError::MalformedState);
    }
    validate_instance_status(instance_object)?;
    if !checks::valid_instance_dependencies(instance_object) {
        return Err(TfStateError::MalformedState);
    }
    Ok(())
}

fn resource_header<'a>(
    object: &'a Map<'_>,
) -> Result<(ValidatedBase<'a>, Option<&'a str>), TfStateError> {
    if !matches!(
        object.get("each"),
        None | Some(Value::Null | Value::String(_))
    ) {
        return Err(TfStateError::MalformedState);
    }
    let raw_mode = object
        .get("mode")
        .and_then(Value::as_str)
        .ok_or(TfStateError::MalformedState)?;
    let mode_code = encode_mode(raw_mode)?;
    let resource_type = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or(TfStateError::MalformedState)?;
    let name = object
        .get("name")
        .and_then(Value::as_str)
        .ok_or(TfStateError::MalformedState)?;
    let provider_raw = match object.get("provider") {
        None => None,
        Some(Value::String(provider)) => Some(provider.as_ref()),
        Some(_) => return Err(TfStateError::MalformedState),
    };
    let module = match object.get("module") {
        None | Some(Value::Null) => None,
        Some(Value::String(module)) if module.is_empty() => None,
        Some(Value::String(module)) => Some(module.as_ref()),
        Some(_) => return Err(TfStateError::MalformedState),
    };
    let base = validated_base(mode_code, resource_type, name, module)?;
    Ok((base, provider_raw))
}

fn append_resource(
    value: &Value,
    resources: &mut Vec<TfResource>,
    retained_identity_bytes: &mut usize,
) -> Result<(), TfStateError> {
    let object = value.as_object().ok_or(TfStateError::MalformedState)?;
    let (base, provider_raw) = resource_header(object)?;
    let mut resource_provider = provider_raw
        .map(provider::parse_resource_provider)
        .transpose()?;
    if let Some(declared) = object.get("address") {
        let resolved_declared = declared.as_str().ok_or(TfStateError::MalformedState)?;
        if !declared_address_matches(resolved_declared, &base.base_address) {
            return Err(TfStateError::InvalidIdentity);
        }
    }
    let mut instances = object
        .get("instances")
        .and_then(Value::as_array)
        .ok_or(TfStateError::MalformedState)?
        .iter();
    let mut configuration = None;
    while let Some(instance) = instances.next() {
        let instance_object = instance.as_object().ok_or(TfStateError::MalformedState)?;
        validate_instance_fields(instance_object)?;
        let sensitive = sensitive_id(instance_object)?;
        let key = instance_key(instance_object.get("index_key"))?;
        let deposed = deposed_id(instance_object)?;
        let id = instance_id(instance_object, sensitive)?;
        let parsed_provider = match instance_object.get("provider") {
            None => None,
            Some(Value::String(string_value)) => Some(parse_provider(string_value)?),
            Some(_) => return Err(TfStateError::MalformedState),
        };
        let provider_address = if let Some(provider) = parsed_provider {
            let prior = configuration.as_ref().or_else(|| {
                resource_provider
                    .as_ref()
                    .map(|resource| &resource.configuration)
            });
            match prior {
                Some(present_prior) if present_prior != &provider.configuration => {
                    return Err(TfStateError::InvalidIdentity);
                }
                Some(_) => {}
                None => configuration = Some(provider.configuration),
            }
            provider.address
        } else if instances.as_slice().is_empty() {
            resource_provider
                .take()
                .ok_or(TfStateError::InvalidIdentity)?
                .address
        } else {
            let provider = resource_provider
                .as_ref()
                .ok_or(TfStateError::InvalidIdentity)?;
            Cow::Borrowed(provider.address.as_ref())
        };
        resources.push(assemble_from_base(
            &base,
            provider_address,
            &InstanceIdentifiers { key, id, deposed },
            retained_identity_bytes,
        )?);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) == (raw@ == "managed"@ || raw@ == "data"@),
    (raw@ == "managed"@) ==> result == Ok(1u8),
    (raw@ == "data"@) ==> result == Ok(2u8),
    (raw@ != "managed"@ && raw@ != "data"@)
        ==> result == Err(TfStateError::InvalidIdentity),
))]
#[cfg_attr(inventory_verus, verus_verify)]
fn encode_mode(raw: &str) -> Result<u8, TfStateError> {
    match raw {
        "managed" => Ok(1),
        "data" => Ok(2),
        _ => Err(TfStateError::InvalidIdentity),
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> {
        let base = result->Ok_0;
        base.mode == (if mode_code == 2 { TfMode::DataSource } else { TfMode::Managed })
            && base.base_address@.len() >= resource_type@.len() + 1 + name@.len()
            && base.base_address@.drop(
                base.base_address@.len() - (resource_type@.len() + 1 + name@.len())
            ) == resource_type@ + "."@ + name@
    },
))]
#[cfg_attr(inventory_verus, verus_verify)]
fn validated_base<'a>(
    mode_code: u8,
    resource_type: &'a str,
    name: &str,
    module: Option<&str>,
) -> Result<ValidatedBase<'a>, TfStateError> {
    use provider::valid_hcl_identifier;
    if !valid_hcl_identifier(resource_type, MAX_TOKEN) || !valid_hcl_identifier(name, MAX_TOKEN) {
        return Err(TfStateError::InvalidIdentity);
    }
    let canonical_module = module.map(canonicalize_module).transpose()?;
    let parts =
        decision::base_address_parts(mode_code, canonical_module.as_deref(), resource_type, name)
            .ok_or(TfStateError::InvalidIdentity)?;
    let base_address = render_base_address(&parts)?;
    Ok(ValidatedBase {
        mode: parts.mode,
        resource_type,
        base_address,
    })
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> result->Ok_0@ == parts.fragments[0]@
        + parts.fragments[1]@ + parts.fragments[2]@ + parts.fragments[3]@
        + parts.fragments[4]@ + parts.fragments[5]@,
))]
#[cfg_attr(inventory_verus, verus_verify)]
fn render_base_address(parts: &decision::BaseAddressParts<'_>) -> Result<String, TfStateError> {
    let [
        module,
        module_separator,
        mode_prefix,
        resource_type,
        separator,
        name,
    ] = parts.fragments;
    let base_length = module
        .len()
        .checked_add(module_separator.len())
        .and_then(|length| length.checked_add(mode_prefix.len()))
        .and_then(|length| length.checked_add(resource_type.len()))
        .and_then(|length| length.checked_add(separator.len()))
        .and_then(|length| length.checked_add(name.len()))
        .ok_or(TfStateError::InvalidIdentity)?;
    let mut base_address = String::new();
    base_address
        .try_reserve(base_length)
        .map_err(|_| TfStateError::InvalidIdentity)?;
    base_address.push_str(module);
    base_address.push_str(module_separator);
    base_address.push_str(mode_prefix);
    base_address.push_str(resource_type);
    base_address.push_str(separator);
    base_address.push_str(name);
    Ok(base_address)
}

#[cfg(kani)]
pub(crate) fn assemble_resource(
    mode_code: u8,
    resource_type: &str,
    name: &str,
    provider_raw: &str,
    module: Option<&str>,
    key: InstanceSelector<&str>,
    id: Option<&str>,
) -> Result<TfResource, TfStateError> {
    let base = validated_base(mode_code, resource_type, name, module)?;
    let provider = parse_provider(provider_raw)?.address;
    if let Some(id) = id {
        validate_id(id)?;
    }
    let mut retained_identity_bytes = 0;
    assemble_from_base(
        &base,
        provider,
        &InstanceIdentifiers {
            key,
            id,
            deposed: None,
        },
        &mut retained_identity_bytes,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
struct InstanceIdentifiers<'a> {
    key: InstanceSelector<&'a str>,
    id: Option<&'a str>,
    deposed: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Ok) ==> {
        let resource = result->Ok_0;
        resource.provider@ == provider.as_ref()@
            && resource.resource_type@ == base.resource_type@
            && resource.mode == base.mode
            && (match identifiers.key {
                InstanceSelector::None => {
                    resource.instance_key is None
                        && resource.address@ == base.base_address@
                },
                InstanceSelector::Index(index) => {
                    resource.instance_key == Some(InstanceKey::Index(index))
                        && resource.address@.len() >= base.base_address@.len() + 2
                        && resource.address@.take(base.base_address@.len() + 1)
                            == base.base_address@ + "["@
                        && resource.address@.drop(resource.address@.len() - 1) == "]"@
                },
                InstanceSelector::Key(raw) => {
                    resource.instance_key is Some
                        && resource.instance_key->Some_0 is Key
                        && resource.instance_key->Some_0->Key_0@ == raw@
                        && resource.address@.len() >= base.base_address@.len() + 4
                        && resource.address@.take(base.base_address@.len() + 2)
                            == base.base_address@ + "[\""@
                        && resource.address@.drop(resource.address@.len() - 2) == "\"]"@
                },
            })
            && (resource.id is Some) == (identifiers.id is Some)
            && ((identifiers.id is Some) ==> resource.id->Some_0@ == identifiers.id->Some_0@)
            && (resource.deposed is Some) == (identifiers.deposed is Some)
            && ((identifiers.deposed is Some) ==> resource.deposed->Some_0.as_str()@
                == identifiers.deposed->Some_0@)
    },
))]
#[cfg_attr(inventory_verus, verus_verify)]
fn assemble_from_base(
    base: &ValidatedBase<'_>,
    provider: Cow<'_, str>,
    identifiers: &InstanceIdentifiers<'_>,
    retained_identity_bytes: &mut usize,
) -> Result<TfResource, TfStateError> {
    let parts = decision::instance_address_parts(&base.base_address, &identifiers.key);
    let mut digits = [0; MAX_DECIMAL_INDEX_DIGITS];
    let index_text = match &parts.key {
        Some(InstanceKey::Index(index)) => format_decimal_index(*index, &mut digits)?,
        _ => "",
    };
    let address_len = instance_address_length(&parts, index_text)?;
    let identity_bytes = retained_identity_size(
        address_len,
        base.resource_type,
        provider.as_ref(),
        parts.key.as_ref(),
        &(identifiers.id, identifiers.deposed),
    )?;
    let next_retained = decision::admit_identity_bytes(
        *retained_identity_bytes,
        identity_bytes,
        MAX_RETAINED_IDENTITY_BYTES,
    )
    .ok_or(TfStateError::InvalidIdentity)?;
    let mut address = String::new();
    address
        .try_reserve(address_len)
        .map_err(|_| TfStateError::InvalidIdentity)?;
    address.push_str(parts.base);
    address.push_str(parts.opening);
    let instance_key = match parts.key {
        None => None,
        Some(InstanceKey::Index(index)) => {
            address.push_str(index_text);
            Some(InstanceKey::Index(index))
        }
        Some(InstanceKey::Key(raw)) => {
            quote_key(&mut address, raw);
            Some(InstanceKey::Key(copy_string(raw)?))
        }
    };
    address.push_str(parts.closing);
    let resource = decision::ResourceIdentity {
        address,
        provider: own_string(provider)?,
        resource_type: copy_string(base.resource_type)?,
        mode: base.mode,
        instance_key,
        id: identifiers.id.map(copy_string).transpose()?,
        deposed: identifiers
            .deposed
            .map(|value| DeposedKey::try_from(copy_string(value)?))
            .transpose()?,
    };
    *retained_identity_bytes = next_retained;
    Ok(resource)
}

fn retained_identity_size(
    address_len: usize,
    resource_type: &str,
    provider: &str,
    key: Option<&InstanceKey<&str>>,
    identifiers: &(Option<&str>, Option<&str>),
) -> Result<usize, TfStateError> {
    let (id, deposed) = *identifiers;
    [
        address_len,
        provider.len(),
        resource_type.len(),
        match key {
            Some(InstanceKey::Key(value)) => value.len(),
            None | Some(InstanceKey::Index(_)) => 0,
        },
        id.map_or(0, str::len),
        deposed.map_or(0, str::len),
    ]
    .into_iter()
    .try_fold(0_usize, |total, size| total.checked_add(size))
    .ok_or(TfStateError::InvalidIdentity)
}

fn instance_address_length(
    parts: &InstanceAddressParts<'_>,
    index_text: &str,
) -> Result<usize, TfStateError> {
    let key_length = match &parts.key {
        None => 0,
        Some(InstanceKey::Index(_)) => index_text.len(),
        Some(InstanceKey::Key(value)) if valid_key(value) => provider::quoted_key_length(value)?,
        Some(InstanceKey::Key(_)) => return Err(TfStateError::InvalidIdentity),
    };
    [
        parts.base.len(),
        parts.opening.len(),
        key_length,
        parts.closing.len(),
    ]
    .into_iter()
    .try_fold(0_usize, usize::checked_add)
    .ok_or(TfStateError::InvalidIdentity)
}

fn format_decimal_index(
    mut index: u64,
    digits: &mut [u8; MAX_DECIMAL_INDEX_DIGITS],
) -> Result<&str, TfStateError> {
    for (position, slot) in digits.iter_mut().enumerate().rev() {
        let (remaining, digit) = decision::decimal_step(index);
        *slot = digit;
        if remaining == 0 {
            return digits
                .get(position..)
                .and_then(|text| std::str::from_utf8(text).ok())
                .ok_or(TfStateError::InvalidIdentity);
        }
        index = remaining;
    }
    Err(TfStateError::InvalidIdentity)
}

fn addresses_unique(resources: &[TfResource]) -> bool {
    if resources.len() < 2 {
        return true;
    }
    let mut addresses: Vec<(&str, Option<&str>)> = Vec::new();
    if addresses.try_reserve_exact(resources.len()).is_err() {
        return false;
    }
    addresses.extend(
        resources
            .iter()
            .map(|resource| (resource.address.as_str(), resource.deposed.as_deref())),
    );
    addresses.sort_unstable();
    !addresses
        .windows(2)
        .any(|pair| matches!(pair, [left, right] if left == right))
}

fn instance_key<'a>(
    value: Option<&'a Value<'_>>,
) -> Result<InstanceSelector<&'a str>, TfStateError> {
    match value {
        None | Some(Value::Null) => Ok(InstanceSelector::None),
        Some(number @ Value::Number(_)) => number
            .as_u64()
            .map(InstanceSelector::Index)
            .ok_or(TfStateError::InvalidIdentity),
        Some(Value::String(raw)) => {
            if valid_key(raw) {
                Ok(InstanceSelector::Key(raw.as_ref()))
            } else {
                Err(TfStateError::InvalidIdentity)
            }
        }
        Some(_) => Err(TfStateError::MalformedState),
    }
}

fn deposed_id<'a>(object: &'a Map<'_>) -> Result<Option<&'a str>, TfStateError> {
    match object.get("deposed") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if value.is_empty() => Ok(None),
        Some(Value::String(value)) if valid_deposed_key(value) => Ok(Some(value)),
        Some(Value::String(_)) => Err(TfStateError::InvalidIdentity),
        Some(_) => Err(TfStateError::MalformedState),
    }
}

fn valid_deposed_key(value: &str) -> bool {
    value.len() == 8
}

fn sensitive_id(instance: &Map<'_>) -> Result<bool, TfStateError> {
    let paths = match instance.get("sensitive_attributes") {
        None | Some(Value::Null) => return Ok(false),
        Some(Value::Array(paths)) => paths,
        Some(_) => return Err(TfStateError::MalformedState),
    };
    let mut sensitive = false;
    for path in paths {
        let steps = path.as_array().ok_or(TfStateError::MalformedState)?;
        steps.iter().try_for_each(validate_sensitive_path_step)?;
        let Some(first) = steps.first() else {
            sensitive = true;
            continue;
        };
        let value = first.as_object().and_then(|step| step.get("value"));
        let key = match value {
            Some(Value::Object(typed)) => typed.get("value"),
            other => other,
        };
        sensitive |= key.and_then(Value::as_str) == Some("id");
    }
    Ok(sensitive)
}

fn validate_sensitive_path_step(step: &Value<'_>) -> Result<(), TfStateError> {
    let Value::Object(fields) = step else {
        return Err(TfStateError::MalformedState);
    };
    if fields.len() != 2 {
        return Err(TfStateError::MalformedState);
    }
    match (
        fields.get("type").and_then(Value::as_str),
        fields.get("value"),
    ) {
        (Some("get_attr"), Some(Value::String(_))) | (Some("index"), Some(Value::String(_))) => {
            Ok(())
        }
        (Some("index"), Some(value @ Value::Number(_)))
            if outputs::matches_descriptor(&Value::String(Cow::Borrowed("number")), value, 1) =>
        {
            Ok(())
        }
        (Some("index"), Some(Value::Object(value))) if outputs::valid_typed_index_key(value) => {
            Ok(())
        }
        _ => Err(TfStateError::MalformedState),
    }
}

fn instance_id<'a>(object: &'a Map<'_>, sensitive: bool) -> Result<Option<&'a str>, TfStateError> {
    let attributes = instance_attributes(object, "attributes")?;
    let flat = instance_attributes(object, "attributes_flat")?;
    if flat.is_some_and(|fields| {
        fields
            .values()
            .any(|value| !matches!(value, Value::Null | Value::String(_)))
    }) {
        return Err(TfStateError::MalformedState);
    }
    let id = match object.get("id") {
        None => None,
        Some(Value::String(value)) => {
            validate_id(value)?;
            Some(value.as_ref())
        }
        Some(_) => return Err(TfStateError::MalformedState),
    };
    let provider_id = attributes.or(flat).and_then(attribute_id);
    let inner_id = match (id, provider_id) {
        (Some(direct), Some(nested)) if direct != nested => {
            return Err(TfStateError::InvalidIdentity);
        }
        _ => id.or(provider_id),
    };
    if sensitive { Ok(None) } else { Ok(inner_id) }
}

fn attribute_id<'a>(fields: &'a Map<'_>) -> Option<&'a str> {
    fields.get("id")?.as_str().filter(|id| valid_id(id))
}

fn instance_attributes<'a, 'src>(
    object: &'a Map<'src>,
    field: &str,
) -> Result<Option<&'a Map<'src>>, TfStateError> {
    object
        .get(field)
        .map(|value| value.as_object().ok_or(TfStateError::MalformedState))
        .transpose()
}

fn validate_schema_version(instance: &Map<'_>) -> Result<(), TfStateError> {
    let value = instance.get("schema_version");
    let (present, numeric, unsigned) = match value {
        None => (false, false, false),
        Some(version @ Value::Number(_)) => (true, true, version.as_u64().is_some()),
        Some(_) => (true, false, false),
    };
    decision::metadata_result(decision::schema_version_disposition(
        present, numeric, unsigned,
    ))
}

fn validate_instance_status(instance: &Map<'_>) -> Result<(), TfStateError> {
    let value = instance.get("status");
    let (present, string, recognized) = match value {
        None => (false, false, false),
        Some(Value::String(status)) => (true, true, matches!(status.as_ref(), "" | "tainted")),
        Some(_) => (true, false, false),
    };
    decision::metadata_result(decision::status_disposition(present, string, recognized))
}

fn valid_key(value: &str) -> bool {
    value.len() <= MAX_TOKEN
}

fn validate_lineage(value: &str) -> Result<(), TfStateError> {
    let bounded = value.len() <= MAX_LINEAGE;
    if decision::identity_fields_valid(
        !value.is_empty(),
        bounded,
        bounded && !value.chars().any(char::is_control) && !value.trim().is_empty(),
    ) {
        Ok(())
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

fn valid_id(value: &str) -> bool {
    let bounded = value.len() <= MAX_ID;
    decision::identity_fields_valid(
        !value.is_empty(),
        bounded,
        bounded && !value.chars().any(char::is_control) && !value.trim().is_empty(),
    )
}

fn validate_id(value: &str) -> Result<(), TfStateError> {
    valid_id(value)
        .then_some(())
        .ok_or(TfStateError::InvalidIdentity)
}

#[cfg(test)]
mod tests {
    use super::{DeposedKey, TfInstanceKey, TfStateError, parse_tf_state};
    use crate::iac::terraform_coverage::{
        CoverageFailure, StateFileEvidence, TerraformCoverage, classify_state_source,
    };
    use serde_json::{Value, json};

    fn instance_document(instances: Value) -> String {
        json!({
            "version": 4, "serial": 7, "lineage": "L", "resources": [{
                "mode": "managed", "type": "aws_item", "name": "b", "provider": "hashicorp/aws",
                "instances": instances
            }]
        })
        .to_string()
    }

    fn capture_instances(instances: Value) -> TerraformCoverage {
        classify_state_source(StateFileEvidence::Readable(
            instance_document(instances).as_bytes(),
        ))
    }

    fn assert_instance_ids(instances: Value, expected: &[Option<&str>]) {
        let document = instance_document(instances);
        let parsed = parse_tf_state(document.as_bytes());
        assert!(
            matches!(&parsed, Ok(state) if state.resources.len() == expected.len()
            && state.resources.iter().zip(expected).enumerate().all(|(index, (resource, id))| {
                resource.address == format!("aws_item.b[{index}]") && resource.id.as_deref() == *id
            }))
        );
        let coverage = classify_state_source(StateFileEvidence::Readable(document.as_bytes()));
        assert!(matches!(coverage, TerraformCoverage::Complete(capture)
            if parsed.as_ref() == Ok(capture.state())));
    }

    #[test]
    fn deposed_key_requires_eight_decoded_bytes() {
        for valid in ["deadbeef", "zzzzzzzz", "éééé", "abcd\0efg"] {
            assert_eq!(DeposedKey::try_from(valid.to_owned()).as_deref(), Ok(valid));
        }
        for invalid in ["", "zzzzzzz", "zzzzzzzzz", "éxxxxxxx"] {
            assert_eq!(
                DeposedKey::try_from(invalid.to_owned()),
                Err(TfStateError::InvalidIdentity),
                "{invalid:?}"
            );
        }
    }

    #[test]
    fn capture_preserves_opaque_deposed_keys_and_scopes_collisions_to_the_address() {
        let accepted = capture_instances(json!([
            {"index_key": 0, "deposed": "zzzzzzzz"},
            {"index_key": 0, "deposed": "zzzzzzzZ"},
            {"index_key": 0, "deposed": "éééé"},
            {"index_key": 1, "deposed": "zzzzzzzz"},
            {"index_key": 1, "deposed": "abcd\0efg"}
        ]));
        assert!(matches!(accepted, TerraformCoverage::Complete(capture)
        if capture.state().resources.iter().map(|resource| {
            (resource.address.as_str(), resource.deposed.as_deref())
        }).eq([
            ("aws_item.b[0]", Some("zzzzzzzz")),
            ("aws_item.b[0]", Some("zzzzzzzZ")),
            ("aws_item.b[0]", Some("éééé")),
            ("aws_item.b[1]", Some("zzzzzzzz")),
            ("aws_item.b[1]", Some("abcd\0efg")),
        ])));

        let invalid =
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity));
        assert_eq!(
            capture_instances(json!([
                {"index_key": 0, "deposed": "zzzzzzzz"},
                {"index_key": 0, "deposed": "zzzzzzzz"}
            ])),
            invalid
        );
        assert_eq!(capture_instances(json!([{"deposed": "zzzzzzz"}])), invalid);
    }

    #[test]
    fn capture_preserves_selector_spelling_metadata_and_wire_order() -> Result<(), TfStateError> {
        let document = instance_document(json!([
            {"index_key": u64::MAX, "id": "last-index"},
            {"index_key": 0, "id": "first-index"},
            {"index_key": "${é}", "id": "literal-key"},
            {"id": "unindexed"}
        ]));
        let bytes = document.as_bytes();
        let parsed = parse_tf_state(bytes)?;
        let coverage = classify_state_source(StateFileEvidence::Readable(bytes));
        assert!(matches!(coverage, TerraformCoverage::Complete(capture)
            if capture.state() == &parsed));
        let expected = [
            (
                "aws_item.b[18446744073709551615]",
                Some(TfInstanceKey::Index(u64::MAX)),
                Some("last-index"),
            ),
            (
                "aws_item.b[0]",
                Some(TfInstanceKey::Index(0)),
                Some("first-index"),
            ),
            (
                r#"aws_item.b["$${é}"]"#,
                Some(TfInstanceKey::Key("${é}".to_owned())),
                Some("literal-key"),
            ),
            ("aws_item.b", None, Some("unindexed")),
        ];
        let identities = parsed.resources.iter().map(|resource| {
            (
                resource.address.as_str(),
                resource.instance_key.as_ref(),
                resource.id.as_deref(),
            )
        });
        assert!(
            identities.eq(expected
                .iter()
                .map(|(address, key, id)| (*address, key.as_ref(), *id)))
        );
        Ok(())
    }

    #[test]
    fn explicit_ids_are_validated_before_redaction_and_omission_remains_valid() {
        assert_instance_ids(json!([{"index_key": 0, "id": "before"}]), &[Some("before")]);
        for (id, error) in [
            (Value::Null, TfStateError::MalformedState),
            (json!(42), TfStateError::MalformedState),
            (json!("  "), TfStateError::InvalidIdentity),
            (json!("x".repeat(1025)), TfStateError::InvalidIdentity),
        ] {
            for sensitive in [json!([]), json!([[]])] {
                let document = instance_document(json!([
                    {"index_key": 0, "id": "partial"},
                    {"index_key": 1, "id": id, "attributes": {"id": "fallback"},
                     "sensitive_attributes": sensitive}
                ]));
                let bytes = document.as_bytes();
                assert_eq!(parse_tf_state(bytes), Err(error.clone()));
                assert_eq!(
                    classify_state_source(StateFileEvidence::Readable(bytes)),
                    TerraformCoverage::Failed(CoverageFailure::InvalidState(error.clone()))
                );
            }
        }
        assert_instance_ids(
            json!([{"index_key": 0}, {"index_key": 1, "sensitive_attributes": [[]]}]),
            &[None, None],
        );
    }

    fn sensitive_numeric_index_document(index: &str) -> String {
        format!(
            r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{{"id":"secret","sensitive_attributes":[[{{"type":"index","value":{index}}}]]}}]}}]}}"#
        )
    }

    #[test]
    fn bare_sensitive_numeric_indexes_use_cty_number_bounds() {
        let capture = |index| {
            let document = sensitive_numeric_index_document(index);
            let parsed = parse_tf_state(document.as_bytes());
            let coverage = classify_state_source(StateFileEvidence::Readable(document.as_bytes()));
            (parsed, coverage)
        };

        let (parsed, coverage) = capture("1e646456991");
        assert!(matches!(&parsed, Ok(state)
            if state.resources.len() == 1 && state.resources[0].id.as_deref() == Some("secret")));
        assert!(matches!(coverage, TerraformCoverage::Complete(_)));

        let (next_parsed, next_coverage) = capture("9e646456992");
        assert_eq!(next_parsed, Err(TfStateError::MalformedState));
        assert_eq!(
            next_coverage,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );

        let (next_parsed, next_coverage) = capture("-1e646456991");
        assert!(matches!(&next_parsed, Ok(state)
            if state.resources.len() == 1 && state.resources[0].id.as_deref() == Some("secret")));
        assert!(matches!(next_coverage, TerraformCoverage::Complete(_)));
    }

    #[test]
    fn typed_numeric_sensitive_indexes_use_cty_number_bounds() {
        let capture = |value: &str| {
            let document = format!(
                r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws","instances":[{{"id":"secret","sensitive_attributes":[[{{"type":"index","value":{{"type":"number","value":"{value}"}}}}]]}}]}}]}}"#
            );
            let parsed = parse_tf_state(document.as_bytes());
            let coverage = classify_state_source(StateFileEvidence::Readable(document.as_bytes()));
            (parsed, coverage)
        };

        let (parsed, coverage) = capture("1");
        assert!(matches!(&parsed, Ok(state)
            if state.resources.len() == 1 && state.resources[0].id.as_deref() == Some("secret")));
        assert!(matches!(coverage, TerraformCoverage::Complete(_)));

        for value in ["+.1e+401", "01."] {
            let (next_parsed, next_coverage) = capture(value);
            assert!(
                matches!(&next_parsed, Ok(state)
                if state.resources.len() == 1 && state.resources[0].id.as_deref() == Some("secret")),
                "{value:?}"
            );
            assert!(
                matches!(next_coverage, TerraformCoverage::Complete(_)),
                "{value:?}"
            );
        }

        let (next_parsed, next_coverage) = capture("1e646456991");
        assert!(matches!(&next_parsed, Ok(state)
            if state.resources.len() == 1 && state.resources[0].id.as_deref() == Some("secret")));
        assert!(matches!(next_coverage, TerraformCoverage::Complete(_)));

        let (next_parsed, next_coverage) = capture("9e646456992");
        assert_eq!(next_parsed, Err(TfStateError::MalformedState));
        assert_eq!(
            next_coverage,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::MalformedState))
        );

        for value in ["", ".", "1e", "1..", " 1"] {
            let (next_parsed, next_coverage) = capture(value);
            assert_eq!(next_parsed, Err(TfStateError::MalformedState), "{value:?}");
            assert_eq!(
                next_coverage,
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                )),
                "{value:?}"
            );
        }

        let string_key = instance_document(json!([{
            "id": "secret",
            "sensitive_attributes": [[{"type": "index", "value": "1"}]]
        }]));
        assert!(matches!(
            parse_tf_state(string_key.as_bytes()),
            Ok(state) if state.resources[0].id.as_deref() == Some("secret")
        ));
    }

    #[test]
    fn modern_provider_metadata_takes_precedence_over_flat_identity() {
        assert_instance_ids(
            json!([
                {"index_key": 0, "attributes": {"id": null}, "attributes_flat": {"id": "old"}},
                {"index_key": 1, "attributes_flat": {"id": null, "optional": null}},
                {"index_key": 2, "attributes": {"id": "provider-id"}, "attributes_flat": {"id": "old"}},
                {"index_key": 3, "attributes": {"id": false}, "attributes_flat": {"id": "old"}},
                {"index_key": 4, "attributes": {}, "attributes_flat": {"id": "old"}}
            ]),
            &[None, None, Some("provider-id"), None, None],
        );

        for instance in [
            json!({"index_key": 0, "id": 42}),
            json!({"index_key": 0, "id": null}),
            json!({"index_key": 0, "attributes_flat": {"id": {}}}),
        ] {
            let coverage = capture_instances(json!([instance]));
            assert_eq!(
                coverage,
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                ))
            );
        }
    }

    #[test]
    fn sensitive_id_conflicts_are_rejected_without_exposing_values() {
        let capture = |id: &str, nested_id: &str| {
            let document = instance_document(json!([{
                "index_key": 0,
                "id": id,
                "attributes": {"id": nested_id},
                "sensitive_attributes": [[]]
            }]));
            let parsed = parse_tf_state(document.as_bytes());
            let coverage = classify_state_source(StateFileEvidence::Readable(document.as_bytes()));
            (parsed, coverage)
        };

        let (parsed, coverage) = capture("direct-secret", "nested-secret");
        assert_eq!(parsed, Err(TfStateError::InvalidIdentity));
        assert_eq!(
            coverage,
            TerraformCoverage::Failed(CoverageFailure::InvalidState(TfStateError::InvalidIdentity))
        );
        let rendered = format!("{parsed:?} {coverage:?}");
        assert!(!rendered.contains("direct-secret") && !rendered.contains("nested-secret"));

        let (next_parsed, next_coverage) = capture("matching-secret", "matching-secret");
        assert!(matches!(&next_parsed, Ok(state)
            if state.resources.len() == 1 && state.resources[0].id.is_none()));
        assert!(matches!(&next_coverage, TerraformCoverage::Complete(state)
            if state.state().resources.len() == 1 && state.state().resources[0].id.is_none()));
        let parsed_rendered = format!("{next_parsed:?} {next_coverage:?}");
        assert!(!parsed_rendered.contains("matching-secret"));
    }

    #[test]
    fn provider_ids_are_retained_only_when_valid() {
        let max_id = "x".repeat(1024);
        assert_instance_ids(
            json!([
                {"index_key": 0, "attributes": {"id": "  "}},
                {"index_key": 1, "attributes": {"id": "x".repeat(1025)}},
                {"index_key": 2, "attributes_flat": {"id": "\n"}},
                {"index_key": 3, "id": "direct", "attributes": {"id": " "}},
                {"index_key": 4, "attributes": {"id": max_id.as_str()}}
            ]),
            &[None, None, None, Some("direct"), Some(max_id.as_str())],
        );
    }

    #[test]
    fn dependencies_require_config_addresses_before_publication() {
        let capture = |dependencies| {
            capture_instances(json!([
                {"index_key": 0, "id": "first", "dependencies": []},
                {"index_key": 1, "id": "second", "dependencies": dependencies}
            ]))
        };
        let valid = || {
            capture(json!([
                "aws_item.root",
                "module.net.module.é.data.aws_item.selected",
                r#"module.net["west"].aws_item.root"#,
                format!("module.net.aws_item.{}", "x".repeat(256))
            ]))
        };
        let accepted = valid();
        assert!(matches!(&accepted, TerraformCoverage::Complete(state)
            if matches!(state.state().resources.as_ref(), [first, second]
                if first.address == "aws_item.b[0]" && first.id.as_deref() == Some("first")
                    && second.address == "aws_item.b[1]" && second.id.as_deref() == Some("second"))));
        for malformed in [
            json!(42),
            json!(null),
            json!(["aws_item.root", false]),
            json!(["aws_item.root", ""]),
            json!(["aws_item.root[0]"]),
            json!([r#"module.net["west"].aws_item.root[0]"#]),
            json!(["module.net"]),
            json!(["var.region"]),
            json!(["module.net.output.endpoint"]),
            json!(["aws_item.root.id"]),
            json!([format!("module.net.aws_item.{}", "x".repeat(257))]),
        ] {
            assert_eq!(
                capture(malformed),
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                ))
            );
        }
        assert_eq!(valid(), accepted);
    }

    #[test]
    fn flat_attributes_allow_null_values_and_strings_even_when_redacted() {
        let capture = |flat, sensitive| {
            capture_instances(json!([
                {"index_key": 0, "attributes": {"id": 42, "details": {"enabled": true}}},
                {"index_key": 1, "attributes_flat": flat, "sensitive_attributes": sensitive}
            ]))
        };
        let redacted = || json!([[]]);
        let valid = || {
            capture(
                json!({"id": "secret-id", "count": "2", "optional": null}),
                redacted(),
            )
        };
        let accepted = valid();
        assert!(matches!(&accepted, TerraformCoverage::Complete(state)
            if matches!(state.state().resources.as_ref(), [provider, flat]
                if provider.address == "aws_item.b[0]" && provider.id.is_none()
                    && flat.address == "aws_item.b[1]" && flat.id.is_none())));
        for malformed in [
            json!({"id": 42}),
            json!({"id": "secret-id", "count": 2}),
            json!({"id": "secret-id", "tags": {}}),
        ] {
            for sensitive in [json!([]), redacted()] {
                assert_eq!(
                    capture(malformed.clone(), sensitive),
                    TerraformCoverage::Failed(CoverageFailure::InvalidState(
                        TfStateError::MalformedState
                    ))
                );
            }
        }
        assert_eq!(valid(), accepted);
    }

    #[test]
    fn compound_sensitive_keys_preserve_redaction_and_fail_atomically() {
        let compound =
            json!({"type":["object",{"secret":"string"}],"value":{"secret":"set-secret"}});
        let set_path = |key: &Value| {
            json!([
                {"type":"get_attr","value":"items"},
                {"type":"index","value":key},
                {"type":"get_attr","value":"secret"}
            ])
        };
        let document = |key: &Value| {
            json!({
                "version":4,"serial":7,"lineage":"L","resources":[{
                    "mode":"managed","type":"aws_item","name":"b","provider":"hashicorp/aws",
                    "instances":[{
                        "index_key":0,
                        "attributes":{"id":"public-id","items":[{"secret":"set-secret"}]},
                        "sensitive_attributes":[set_path(&compound)]
                    },{
                        "index_key":1,
                        "attributes":{"id":"marked-id","items":[{"secret":"set-secret"}]},
                        "sensitive_attributes":[[{"type":"get_attr","value":"id"}],set_path(key)]
                    }]
                }]
            })
            .to_string()
        };
        let capture =
            |raw: &str| classify_state_source(StateFileEvidence::Readable(raw.as_bytes()));
        let accepted = capture(&document(&compound));
        assert!(matches!(&accepted, TerraformCoverage::Complete(state)
            if matches!(state.state().resources.as_ref(), [public, marked]
                if public.address == "aws_item.b[0]" && public.id.as_deref() == Some("public-id")
                    && marked.address == "aws_item.b[1]" && marked.id.is_none())));
        let rendered = format!("{accepted:?}");
        assert!(!rendered.contains("marked-id") && !rendered.contains("set-secret"));

        let omitted = json!({"type":["object",{"secret":"string"}],"value":{}});
        assert_eq!(capture(&document(&omitted)), accepted);
        let converted = json!({"type":["object",{"secret":"string"}],"value":{"secret":true}});
        assert_eq!(capture(&document(&converted)), accepted);
        for malformed in [
            json!({"type":["object",{"secret":"string"}],"value":{"secret":[]}}),
            json!({"type":["object",{"secret":"string"}],"value":{"unknown":"secret"}}),
            json!({"type":["object",{"secret":"string"}],"value":null}),
            json!({"type":["list","invalid"],"value":[]}),
            json!({"type":["tuple",["string","bool"]],"value":["short"]}),
            json!({"type":["map","string"],"value":{},"extra":true}),
        ] {
            assert_eq!(
                capture(&document(&malformed)),
                TerraformCoverage::Failed(CoverageFailure::InvalidState(
                    TfStateError::MalformedState
                ))
            );
        }
    }

    #[test]
    fn rejects_empty_instances_with_malformed_resource_containers() {
        for instances in ["null", "{}", "\"wrong\""] {
            let state = format!(
                r#"{{"version":4,"serial":7,"lineage":"L","resources":[{{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":{instances}}}]}}"#
            );
            assert_eq!(
                parse_tf_state(state.as_bytes()),
                Err(TfStateError::MalformedState)
            );
        }
    }

    #[test]
    fn empty_instances_are_accepted_and_non_array_instances_are_rejected() {
        let empty = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"empty","provider":"hashicorp/aws","instances":[]},{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}"#;
        let parsed = parse_tf_state(empty);
        assert!(matches!(
            parsed,
            Ok(state)
                if state.resources.len() == 1
                    && state.resources[0].address == "aws_s3_bucket.b"
                    && state.resources[0].id.as_deref() == Some("b-1")
        ));

        let invalid = br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":{}}]}"#;
        assert_eq!(parse_tf_state(invalid), Err(TfStateError::MalformedState));
    }
}
