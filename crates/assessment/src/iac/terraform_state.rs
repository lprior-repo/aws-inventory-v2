use serde_json::{Map, Value};
use thiserror::Error;

mod decision;

const MAX_ID: usize = 1024;
const MAX_LINEAGE: usize = 1024;
const MAX_MODULE: usize = 1024;
const MAX_PROVIDER: usize = 512;
const MAX_PROVIDER_SEGMENT: usize = 128;
const MAX_TOKEN: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TfMode {
    Managed,
    DataSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TfInstanceKey {
    Index(u64),
    Key(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TfResource {
    pub address: String,
    pub provider: String,
    pub resource_type: String,
    pub mode: TfMode,
    pub instance_key: Option<TfInstanceKey>,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TfState {
    pub version: u64,
    pub serial: u64,
    pub lineage: String,
    pub resources: Box<[TfResource]>,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TfStateError {
    #[error("terraform state JSON is malformed")]
    MalformedState,
    #[error("terraform state version {0} is unsupported")]
    UnsupportedVersion(u64),
    #[error("terraform state identity is malformed")]
    InvalidIdentity,
}

pub fn parse_tf_state(bytes: &[u8]) -> Result<TfState, TfStateError> {
    let root: Value = serde_json::from_slice(bytes).map_err(|_| TfStateError::MalformedState)?;
    let object = root.as_object().ok_or(TfStateError::MalformedState)?;
    let version = object
        .get("version")
        .ok_or(TfStateError::MalformedState)?
        .as_u64()
        .ok_or(TfStateError::MalformedState)?;
    if version != 4 {
        return Err(TfStateError::UnsupportedVersion(version));
    }
    let serial = object
        .get("serial")
        .ok_or(TfStateError::MalformedState)?
        .as_u64()
        .ok_or(TfStateError::MalformedState)?;
    let lineage = object
        .get("lineage")
        .and_then(Value::as_str)
        .ok_or(TfStateError::MalformedState)?;
    validate_lineage(lineage)?;
    let raw_resources = object
        .get("resources")
        .ok_or(TfStateError::MalformedState)?
        .as_array()
        .ok_or(TfStateError::MalformedState)?;
    let mut resources: Vec<TfResource> = Vec::with_capacity(raw_resources.len());
    for raw_resource in raw_resources {
        for resource in parse_resource(raw_resource)? {
            if resources
                .iter()
                .any(|existing| existing.address == resource.address)
            {
                return Err(TfStateError::InvalidIdentity);
            }
            resources.push(resource);
        }
    }
    Ok(TfState {
        version,
        serial,
        lineage: lineage.to_owned(),
        resources: resources.into_boxed_slice(),
    })
}

fn parse_resource(value: &Value) -> Result<Vec<TfResource>, TfStateError> {
    let object = value.as_object().ok_or(TfStateError::MalformedState)?;
    let raw_mode = object
        .get("mode")
        .and_then(Value::as_str)
        .ok_or(TfStateError::MalformedState)?;
    let mode = parse_mode(raw_mode)?;
    let raw_type = object
        .get("type")
        .and_then(Value::as_str)
        .ok_or(TfStateError::MalformedState)?;
    let raw_name = object
        .get("name")
        .and_then(Value::as_str)
        .ok_or(TfStateError::MalformedState)?;
    if !valid_token(raw_type, MAX_TOKEN) || !valid_token(raw_name, MAX_TOKEN) {
        return Err(TfStateError::InvalidIdentity);
    }
    let provider = parse_provider(
        object
            .get("provider")
            .and_then(Value::as_str)
            .ok_or(TfStateError::MalformedState)?,
    )?;
    let module = match object.get("module") {
        None | Some(Value::Null) => None,
        Some(Value::String(module)) => {
            validate_module(module)?;
            Some(module.as_str())
        }
        Some(_) => return Err(TfStateError::MalformedState),
    };
    let prefix = match mode {
        TfMode::Managed => "",
        TfMode::DataSource => "data.",
    };
    let base_address = match module {
        Some(module) => format!("{module}.{prefix}{raw_type}.{raw_name}"),
        None => format!("{prefix}{raw_type}.{raw_name}"),
    };
    if let Some(declared_address) = object.get("address") {
        let declared = declared_address
            .as_str()
            .ok_or(TfStateError::MalformedState)?;
        if declared != base_address {
            return Err(TfStateError::InvalidIdentity);
        }
    }
    let raw_instances = object
        .get("instances")
        .ok_or(TfStateError::MalformedState)?
        .as_array()
        .ok_or(TfStateError::MalformedState)?;
    if raw_instances.is_empty() {
        return Err(TfStateError::InvalidIdentity);
    }
    let mut instances = Vec::with_capacity(raw_instances.len());
    for raw_instance in raw_instances {
        instances.push(parse_instance(raw_instance, &base_address)?);
    }
    Ok(instances
        .into_iter()
        .map(|instance| TfResource {
            address: instance.address,
            provider: provider.clone(),
            resource_type: raw_type.to_owned(),
            mode,
            instance_key: instance.instance_key,
            id: instance.id,
        })
        .collect())
}

struct ParsedInstance {
    address: String,
    instance_key: Option<TfInstanceKey>,
    id: String,
}

fn parse_instance(value: &Value, base_address: &str) -> Result<ParsedInstance, TfStateError> {
    let object = value.as_object().ok_or(TfStateError::MalformedState)?;
    let (instance_key, suffix) = parse_instance_key(object.get("index_key"))?;
    let id = parse_instance_id(object)?;
    let mut address = String::with_capacity(base_address.len() + suffix.len());
    address.push_str(base_address);
    address.push_str(&suffix);
    Ok(ParsedInstance {
        address,
        instance_key,
        id,
    })
}

fn parse_instance_key(
    value: Option<&Value>,
) -> Result<(Option<TfInstanceKey>, String), TfStateError> {
    match value {
        None | Some(Value::Null) => Ok((None, String::new())),
        Some(Value::Number(number)) => {
            let index = number.as_u64().ok_or(TfStateError::InvalidIdentity)?;
            Ok((Some(TfInstanceKey::Index(index)), format!("[{index}]")))
        }
        Some(Value::String(raw_key)) => {
            if !valid_key(raw_key) {
                return Err(TfStateError::InvalidIdentity);
            }
            let key = raw_key.to_owned();
            let suffix = format!("[\"{raw_key}\"]");
            Ok((Some(TfInstanceKey::Key(key)), suffix))
        }
        Some(_) => Err(TfStateError::MalformedState),
    }
}

fn parse_instance_id(object: &Map<String, Value>) -> Result<String, TfStateError> {
    let direct = match object.get("id") {
        None | Some(Value::Null) => None,
        Some(Value::String(id)) => Some(id.as_str()),
        Some(_) => return Err(TfStateError::MalformedState),
    };
    let attribute = object
        .get("attributes")
        .and_then(Value::as_object)
        .and_then(|attributes| attributes.get("id"))
        .map(|value| value.as_str().ok_or(TfStateError::MalformedState))
        .transpose()?;
    let id = match (direct, attribute) {
        (Some(direct), Some(attribute)) if direct == attribute => direct,
        (Some(_), Some(_)) => return Err(TfStateError::InvalidIdentity),
        (Some(direct), None) => direct,
        (None, Some(attribute)) => attribute,
        (None, None) => return Err(TfStateError::InvalidIdentity),
    };
    validate_id(id)?;
    Ok(id.to_owned())
}

fn parse_mode(raw: &str) -> Result<TfMode, TfStateError> {
    let code = match raw {
        "managed" => 1_u8,
        "data" => 2_u8,
        _ => 0_u8,
    };
    if decision::mode_is_managed(code) {
        Ok(TfMode::Managed)
    } else if decision::mode_is_data(code) {
        Ok(TfMode::DataSource)
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

fn parse_provider(raw: &str) -> Result<String, TfStateError> {
    if !decision::identity_fields_valid(
        !raw.is_empty(),
        raw.len() <= MAX_PROVIDER,
        !raw.chars().any(char::is_control),
    ) {
        return Err(TfStateError::InvalidIdentity);
    }
    let unwrapped = match raw.strip_prefix("provider[\"") {
        Some(rest) => {
            let inner = rest
                .strip_suffix("\"]")
                .ok_or(TfStateError::InvalidIdentity)?;
            if inner.contains('"') {
                return Err(TfStateError::InvalidIdentity);
            }
            inner
        }
        None => raw,
    };
    let canonical = unwrapped
        .strip_prefix("registry.terraform.io/")
        .or_else(|| unwrapped.strip_prefix("registry.opentofu.org/"))
        .unwrap_or(unwrapped);
    let mut segments = canonical.split('/');
    let namespace = segments.next().ok_or(TfStateError::InvalidIdentity)?;
    let provider = segments.next().ok_or(TfStateError::InvalidIdentity)?;
    if segments.next().is_some()
        || !valid_provider_segment(namespace)
        || !valid_provider_segment(provider)
    {
        return Err(TfStateError::InvalidIdentity);
    }
    let mut result = String::with_capacity(namespace.len() + 1 + provider.len());
    result.push_str(namespace);
    result.push('/');
    result.push_str(provider);
    Ok(result)
}

fn valid_provider_segment(value: &str) -> bool {
    valid_token(value, MAX_PROVIDER_SEGMENT)
}

fn valid_token(value: &str, max: usize) -> bool {
    if !decision::identity_fields_valid(
        !value.is_empty(),
        value.len() <= max,
        !value.chars().any(char::is_control),
    ) {
        return false;
    }
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == b'_')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn valid_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_TOKEN
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn validate_module(value: &str) -> Result<(), TfStateError> {
    let valid = !value.is_empty()
        && value.len() <= MAX_MODULE
        && !value.chars().any(char::is_control)
        && value.starts_with("module.")
        && value
            .split('.')
            .all(|segment| segment == "module" || valid_token(segment, MAX_TOKEN));
    if valid {
        Ok(())
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

fn validate_lineage(value: &str) -> Result<(), TfStateError> {
    if decision::identity_fields_valid(
        !value.is_empty(),
        value.len() <= MAX_LINEAGE,
        !value.chars().any(char::is_control) && !value.trim().is_empty(),
    ) {
        Ok(())
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

fn validate_id(value: &str) -> Result<(), TfStateError> {
    if decision::identity_fields_valid(
        !value.is_empty(),
        value.len() <= MAX_ID,
        !value.chars().any(char::is_control) && !value.trim().is_empty(),
    ) {
        Ok(())
    } else {
        Err(TfStateError::InvalidIdentity)
    }
}

#[cfg(kani)]
mod proofs {
    use super::{TfInstanceKey, TfMode, TfResource, TfState, TfStateError, parse_tf_state};

    #[kani::proof]
    fn managed_state_retains_identity_and_excludes_sensitive_values() {
        let parsed = parse_tf_state(
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"index_key":0,"id":"b-1","attributes":{"id":"b-1","secret":"state-secret-token"}}],"sensitive_values":{"secret":"state-secret-token"}}],"outputs":{"secret":{"value":"state-secret-token"}}}"#,
        );
        let expected = Ok(TfState {
            version: 4,
            serial: 7,
            lineage: "L".to_owned(),
            resources: vec![TfResource {
                address: "aws_s3_bucket.b[0]".to_owned(),
                provider: "hashicorp/aws".to_owned(),
                resource_type: "aws_s3_bucket".to_owned(),
                mode: TfMode::Managed,
                instance_key: Some(TfInstanceKey::Index(0)),
                id: "b-1".to_owned(),
            }]
            .into_boxed_slice(),
        });
        kani::cover!(
            parsed == expected,
            "managed state accepted with exact identity"
        );
        assert_eq!(parsed, expected);
        let state = parsed.expect("managed fixture is valid");
        let rendered = format!("{state:?}");
        assert!(!rendered.contains("state-secret-token"));
        kani::cover!(
            state.resources[0].mode == TfMode::Managed,
            "managed classified as managed"
        );
        assert_eq!(state.resources[0].mode, TfMode::Managed);
    }

    #[kani::proof]
    fn data_source_is_retained_and_never_managed() {
        let parsed = parse_tf_state(
            br#"{"version":4,"serial":7,"lineage":"L","resources":[{"mode":"data","type":"aws_s3_bucket","name":"b","provider":"provider[\"registry.opentofu.org/hashicorp/aws\"]","instances":[{"attributes":{"id":"b-1"}}]}]}"#,
        );
        let expected = Ok(TfState {
            version: 4,
            serial: 7,
            lineage: "L".to_owned(),
            resources: vec![TfResource {
                address: "data.aws_s3_bucket.b".to_owned(),
                provider: "hashicorp/aws".to_owned(),
                resource_type: "aws_s3_bucket".to_owned(),
                mode: TfMode::DataSource,
                instance_key: None,
                id: "b-1".to_owned(),
            }]
            .into_boxed_slice(),
        });
        kani::cover!(parsed == expected, "data source retained as data source");
        assert_eq!(parsed, expected);
        let state = parsed.expect("data fixture is valid");
        kani::cover!(
            state.resources[0].mode == TfMode::DataSource,
            "data source never managed"
        );
        assert_ne!(state.resources[0].mode, TfMode::Managed);
    }

    #[kani::proof]
    fn unsupported_version_after_success_leaves_no_partial_state() {
        let valid = parse_tf_state(
            br#"{"version":4,"serial":0,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}"#,
        );
        let rejected = parse_tf_state(
            br#"{"version":99,"serial":0,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}"#,
        );
        let repeated = parse_tf_state(
            br#"{"version":4,"serial":0,"lineage":"L","resources":[{"mode":"managed","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}"#,
        );
        assert!(valid.is_ok());
        kani::cover!(
            valid.is_ok() && repeated.is_ok(),
            "accepted repeated through boundary"
        );
        kani::cover!(
            rejected == Err(TfStateError::UnsupportedVersion(99)),
            "unsupported version rejected"
        );
        assert_eq!(rejected, Err(TfStateError::UnsupportedVersion(99)));
        assert_eq!(valid, repeated);
        kani::cover!(valid == repeated, "repeated result preserved");
    }

    #[kani::proof]
    fn malformed_json_and_invalid_identity_are_rejected() {
        let malformed = parse_tf_state(b"{");
        let invalid_mode = parse_tf_state(
            br#"{"version":4,"serial":0,"lineage":"L","resources":[{"mode":"unknown","type":"aws_s3_bucket","name":"b","provider":"hashicorp/aws","instances":[{"id":"b-1"}]}]}"#,
        );
        kani::cover!(
            malformed == Err(TfStateError::MalformedState),
            "malformed JSON rejected"
        );
        kani::cover!(
            invalid_mode == Err(TfStateError::InvalidIdentity),
            "invalid mode rejected"
        );
        assert_eq!(malformed, Err(TfStateError::MalformedState));
        assert_eq!(invalid_mode, Err(TfStateError::InvalidIdentity));
    }

    #[kani::proof]
    #[kani::unwind(40)]
    fn bounded_maximum_shape_retains_every_identity() {
        let mut nested = String::from("\"leaf\"");
        for _ in 0..10 {
            let next = format!("{{\"v\":{nested}}}");
            nested = next;
        }
        let mut json = String::from(
            "{\"version\":4,\"serial\":7,\"lineage\":\"lineage-boundary\",\"resources\":[",
        );
        for resource in 0..4 {
            if resource > 0 {
                json.push(',');
            }
            json.push_str(&format!(
                "{{\"mode\":\"managed\",\"type\":\"aws_s3_bucket\",\"name\":\"bucket{resource}\",\"provider\":\"provider[\\\"registry.terraform.io/hashicorp/aws\\\"]\",\"instances\":["
            ));
            for instance in 0..3 {
                if instance > 0 {
                    json.push(',');
                }
                json.push_str(&format!(
                    "{{\"index_key\":{instance},\"attributes\":{{\"id\":\"id-{resource}-{instance}\",\"ignored\":{nested},\"secret\":\"hidden-{resource}-{instance}\"}}}}"
                ));
            }
            json.push_str("]}");
        }
        json.push_str("]}");
        assert!(json.len() <= 8192);
        let parsed = parse_tf_state(json.as_bytes());
        kani::cover!(parsed.is_ok(), "bounded maximum shape accepted");
        let state = parsed.expect("bounded generated state is valid");
        assert_eq!(state.resources.len(), 12);
        assert_eq!(state.lineage, "lineage-boundary");
        for (position, resource) in state.resources.iter().enumerate() {
            let resource_index = position / 3;
            let instance_index = (position % 3) as u64;
            assert_eq!(resource.mode, TfMode::Managed);
            assert_eq!(resource.provider, "hashicorp/aws");
            assert_eq!(resource.resource_type, "aws_s3_bucket");
            assert_eq!(
                resource.address,
                format!("aws_s3_bucket.bucket{resource_index}[{instance_index}]")
            );
            assert_eq!(
                resource.instance_key,
                Some(TfInstanceKey::Index(instance_index))
            );
            assert_eq!(resource.id, format!("id-{resource_index}-{instance_index}"));
        }
        kani::cover!(
            state.resources.len() == 12,
            "four resources with three instances each retained"
        );
        let rendered = format!("{state:?}");
        assert!(!rendered.contains("hidden-"));
        kani::cover!(
            !rendered.contains("hidden-"),
            "sensitive attributes excluded"
        );
    }
}
