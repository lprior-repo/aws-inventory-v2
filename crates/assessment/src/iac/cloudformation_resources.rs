use serde_json::Value;
use thiserror::Error;

mod decision;

pub(super) const MAX_TEMPLATE_BYTES: usize = 1_048_576;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LogicalId(String);

impl LogicalId {
    pub fn parse(value: &str) -> Result<Self, TemplateError> {
        let length = u64::try_from(value.len()).map_err(|_| TemplateError::InvalidLogicalId)?;
        let first_is_ascii_letter = value
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_alphabetic());
        let all_ascii_alphanumeric = value
            .as_bytes()
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric());
        if !decision::logical_id_admissible(length, first_is_ascii_letter, all_ascii_alphanumeric) {
            return Err(TemplateError::InvalidLogicalId);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ResourceType(String);

impl ResourceType {
    pub fn parse(value: &str) -> Result<Self, TemplateError> {
        let length = u64::try_from(value.len()).map_err(|_| TemplateError::InvalidResourceType)?;
        let (has_type_separator, all_segments_valid) = type_segments(value);
        if !decision::resource_type_admissible(length, has_type_separator, all_segments_valid) {
            return Err(TemplateError::InvalidResourceType);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PhysicalId(String);

impl PhysicalId {
    pub fn parse(value: &str) -> Result<Self, TemplateError> {
        let length = u64::try_from(value.len()).map_err(|_| TemplateError::InvalidPhysicalId)?;
        let controls_absent = !value.chars().any(char::is_control);
        if !decision::physical_id_admissible(true, true, length, controls_absent) {
            return Err(TemplateError::InvalidPhysicalId);
        }
        Ok(Self(value.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CfnDeclaration {
    pub logical_id: LogicalId,
    pub resource_type: ResourceType,
    pub physical_id: Option<PhysicalId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TemplateError {
    #[error("template exceeds the input or declaration budget")]
    LimitExceeded,
    #[error("template JSON is malformed")]
    MalformedJson,
    #[error("template root is not a JSON object")]
    NotObject,
    #[error("template root requires an unsupported transform or intrinsic")]
    UnsupportedRootIntrinsic,
    #[error("template Resources member is absent or is not an object")]
    MissingOrInvalidResources,
    #[error("resource logical ID is invalid")]
    InvalidLogicalId,
    #[error("resource declaration is not an object")]
    InvalidResourceDeclaration,
    #[error("resource Type is absent, invalid, or not a string")]
    InvalidResourceType,
    #[error("resource PhysicalResourceId is invalid")]
    InvalidPhysicalId,
}

pub fn parse_template(bytes: &[u8]) -> Result<Box<[CfnDeclaration]>, TemplateError> {
    parse_with_budget(bytes, 4096)
}

pub(super) fn parse_with_budget(
    bytes: &[u8],
    remaining: usize,
) -> Result<Box<[CfnDeclaration]>, TemplateError> {
    if bytes.len() > MAX_TEMPLATE_BYTES {
        return Err(TemplateError::LimitExceeded);
    }
    let root = super::evidence_json::decode(bytes).map_err(|_| TemplateError::MalformedJson)?;
    let object = root.as_object().ok_or(TemplateError::NotObject)?;
    if unsupported_root(object) {
        return Err(TemplateError::UnsupportedRootIntrinsic);
    }
    let resources = object.get("Resources").and_then(Value::as_object);
    if !decision::resources_map_admissible(resources.is_some()) {
        return Err(TemplateError::MissingOrInvalidResources);
    }
    let resolved_resources = resources.ok_or(TemplateError::MissingOrInvalidResources)?;
    if resolved_resources.len() > remaining.min(4096) {
        return Err(TemplateError::LimitExceeded);
    }
    declarations(resolved_resources.iter())
}

pub(super) fn has_cloudformation_intrinsic_key(values: &serde_json::Map<String, Value>) -> bool {
    values
        .keys()
        .any(|key| key == "Ref" || key.starts_with("Fn::"))
}

pub(super) fn unsupported_root(root: &serde_json::Map<String, Value>) -> bool {
    root.contains_key("Transform") || has_cloudformation_intrinsic_key(root)
}

fn declarations<'a>(
    resources: impl Iterator<Item = (&'a String, &'a Value)>,
) -> Result<Box<[CfnDeclaration]>, TemplateError> {
    resources
        .map(|(raw_id, declaration)| declaration_for(raw_id, declaration))
        .collect::<Result<Vec<_>, _>>()
        .map(Vec::into_boxed_slice)
}

pub(super) fn type_segments(value: &str) -> (bool, bool) {
    if let Some(name) = value.strip_prefix("Custom::") {
        return (
            true,
            !name.is_empty()
                && name.len() <= 60
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'@' | b'-')),
        );
    }
    let mut bytes = value.bytes();
    let mut separated = false;
    let mut in_segment = false;
    while let Some(byte) = bytes.next() {
        match byte {
            b if b.is_ascii_alphanumeric() => in_segment = true,
            b':' if in_segment && bytes.next() == Some(b':') => {
                separated = true;
                in_segment = false;
            }
            _ => return (separated, false),
        }
    }
    (separated, in_segment)
}

pub(super) fn declaration_for(
    raw_id: &str,
    value: &Value,
) -> Result<CfnDeclaration, TemplateError> {
    let object = value
        .as_object()
        .ok_or(TemplateError::InvalidResourceDeclaration)?;
    let raw_type = object
        .get("Type")
        .and_then(Value::as_str)
        .ok_or(TemplateError::InvalidResourceType)?;
    let physical_id = match object.get("PhysicalResourceId") {
        None => None,
        Some(present_value) => {
            let resolved_raw_id = present_value
                .as_str()
                .ok_or(TemplateError::InvalidPhysicalId)?;
            Some(resolved_raw_id)
        }
    };
    declaration_from_fields(raw_id, raw_type, physical_id)
}

pub(super) fn declaration_from_fields(
    raw_id: &str,
    raw_type: &str,
    physical_id: Option<&str>,
) -> Result<CfnDeclaration, TemplateError> {
    let logical_id = LogicalId::parse(raw_id)?;
    let resource_type = ResourceType::parse(raw_type)?;
    let parsed_physical_id = physical_id.map(PhysicalId::parse).transpose()?;
    Ok(CfnDeclaration {
        logical_id,
        resource_type,
        physical_id: parsed_physical_id,
    })
}

#[cfg(kani)]
mod proofs {
    use super::{PhysicalId, TemplateError, declaration_from_fields, declarations};

    #[kani::proof]
    #[kani::unwind(3)]
    fn empty_resources_produce_a_complete_empty_declaration_set() {
        let parsed = declarations(std::iter::empty());
        let empty = parsed.as_ref().is_ok_and(|items| items.is_empty());
        kani::cover!(empty, "empty resource map accepted");
        assert!(empty);
    }

    #[kani::proof]
    #[kani::unwind(18)]
    fn declaration_parser_accepts_symbolically_selected_valid_fields() {
        let include_physical_id: bool = kani::any();
        let physical_id = if include_physical_id {
            Some("bucket-1")
        } else {
            None
        };
        let parsed = declaration_from_fields("Bucket", "AWS::S3::Bucket", physical_id);
        kani::cover!(parsed.is_ok(), "valid declaration is reachable");
        assert_eq!(
            parsed.as_ref().map(|declaration| (
                declaration.logical_id.as_str(),
                declaration.resource_type.as_str(),
                declaration.physical_id.as_ref().map(PhysicalId::as_str),
            )),
            Ok(("Bucket", "AWS::S3::Bucket", physical_id))
        );
    }

    #[kani::proof]
    #[kani::unwind(18)]
    fn declaration_parser_rejects_symbolically_selected_invalid_logical_ids() {
        let invalid: bool = kani::any();
        let raw_id = if invalid { "1Bucket" } else { "Bucket" };
        let parsed = declaration_from_fields(raw_id, "AWS::S3::Bucket", None);
        kani::cover!(
            parsed == Err(TemplateError::InvalidLogicalId),
            "invalid logical ID is reachable"
        );
        if invalid {
            assert_eq!(parsed, Err(TemplateError::InvalidLogicalId));
        } else {
            assert_eq!(
                parsed
                    .as_ref()
                    .map(|declaration| declaration.logical_id.as_str()),
                Ok("Bucket")
            );
        }
    }

    #[kani::proof]
    #[kani::unwind(18)]
    fn declaration_parser_rejects_symbolically_selected_invalid_resource_types() {
        let invalid: bool = kani::any();
        let raw_type = if invalid {
            "AWS:S3:Bucket"
        } else {
            "AWS::S3::Bucket"
        };
        let parsed = declaration_from_fields("Bucket", raw_type, None);
        kani::cover!(
            parsed == Err(TemplateError::InvalidResourceType),
            "invalid resource type is reachable"
        );
        if invalid {
            assert_eq!(parsed, Err(TemplateError::InvalidResourceType));
        } else {
            assert_eq!(
                parsed
                    .as_ref()
                    .map(|declaration| declaration.resource_type.as_str()),
                Ok("AWS::S3::Bucket")
            );
        }
    }

    #[kani::proof]
    #[kani::unwind(18)]
    fn declaration_parser_rejects_symbolically_selected_invalid_physical_ids() {
        let invalid: bool = kani::any();
        let physical_id = if invalid {
            Some("bad\nphysical")
        } else {
            Some("bucket-1")
        };
        let parsed = declaration_from_fields("Bucket", "AWS::S3::Bucket", physical_id);
        kani::cover!(
            parsed == Err(TemplateError::InvalidPhysicalId),
            "invalid physical ID is reachable"
        );
        if invalid {
            assert_eq!(parsed, Err(TemplateError::InvalidPhysicalId));
        } else {
            assert_eq!(
                parsed
                    .as_ref()
                    .map(|declaration| declaration.physical_id.as_ref().map(PhysicalId::as_str)),
                Ok(Some("bucket-1"))
            );
        }
    }
}
