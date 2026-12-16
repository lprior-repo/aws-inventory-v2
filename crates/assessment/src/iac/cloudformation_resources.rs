use serde_json::{Map, Value};
use thiserror::Error;

mod decision;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct LogicalId(String);

impl LogicalId {
    pub fn parse(value: &str) -> Result<Self, TemplateError> {
        if !decision::logical_id_is_valid(value) {
            return Err(TemplateError::InvalidLogicalId);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ResourceType(String);

impl ResourceType {
    pub fn parse(value: &str) -> Result<Self, TemplateError> {
        if !decision::resource_type_is_valid(value) {
            return Err(TemplateError::InvalidResourceType);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PhysicalId(String);

impl PhysicalId {
    pub fn parse(value: &str) -> Result<Self, TemplateError> {
        if !decision::physical_id_is_valid(value) {
            return Err(TemplateError::InvalidPhysicalId);
        }
        Ok(Self(value.to_owned()))
    }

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
    #[error("template JSON is malformed")]
    MalformedJson,
    #[error("template root is not a JSON object")]
    NotObject,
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
    let root: Value = serde_json::from_slice(bytes).map_err(|_| TemplateError::MalformedJson)?;
    let object = root.as_object().ok_or(TemplateError::NotObject)?;
    let resources = object
        .get("Resources")
        .and_then(Value::as_object)
        .ok_or(TemplateError::MissingOrInvalidResources)?;
    declarations(resources)
}

fn declarations(resources: &Map<String, Value>) -> Result<Box<[CfnDeclaration]>, TemplateError> {
    resources
        .iter()
        .map(|(raw_id, declaration)| declaration_for(raw_id, declaration))
        .collect::<Result<Vec<_>, _>>()
        .map(Vec::into_boxed_slice)
}

fn declaration_for(raw_id: &str, value: &Value) -> Result<CfnDeclaration, TemplateError> {
    let logical_id = LogicalId::parse(raw_id)?;
    let object = value
        .as_object()
        .ok_or(TemplateError::InvalidResourceDeclaration)?;
    let raw_type = object
        .get("Type")
        .and_then(Value::as_str)
        .ok_or(TemplateError::InvalidResourceType)?;
    let resource_type = ResourceType::parse(raw_type)?;
    let physical_id = object
        .get("PhysicalResourceId")
        .map(|value| {
            value
                .as_str()
                .ok_or(TemplateError::InvalidPhysicalId)
                .and_then(PhysicalId::parse)
        })
        .transpose()?;
    Ok(CfnDeclaration {
        logical_id,
        resource_type,
        physical_id,
    })
}

#[cfg(kani)]
mod proofs {
    use super::{TemplateError, parse_template};

    #[kani::proof]
    fn template_parser_retains_one_real_declaration() {
        let parsed = parse_template(
            br#"{"Resources":{"Bucket":{"Type":"AWS::S3::Bucket","PhysicalResourceId":"bucket-1"}}}"#,
        );
        kani::cover!(
            parsed.as_ref().is_ok_and(|items| items.len() == 1),
            "valid declaration fixture accepted"
        );
        assert!(parsed.as_ref().is_ok_and(|items| {
            items.len() == 1
                && items.first().is_some_and(|item| {
                    item.logical_id.as_str() == "Bucket"
                        && item.resource_type.as_str() == "AWS::S3::Bucket"
                        && item
                            .physical_id
                            .as_ref()
                            .is_some_and(|id| id.as_str() == "bucket-1")
                })
        }));
    }

    #[kani::proof]
    fn template_parser_accepts_empty_resources() {
        let parsed = parse_template(br#"{"Resources":{}}"#);
        kani::cover!(
            parsed.as_ref().is_ok_and(|items| items.is_empty()),
            "empty declaration set reachable"
        );
        assert_eq!(parsed.map(|items| items.is_empty()), Ok(true));
    }

    #[kani::proof]
    fn template_parser_rejects_invalid_declaration_atomically() {
        let parsed = parse_template(br#"{"Resources":{"Bucket":{"Type":7}}}"#);
        kani::cover!(
            parsed == Err(TemplateError::InvalidResourceType),
            "invalid type rejection reachable"
        );
        assert_eq!(parsed, Err(TemplateError::InvalidResourceType));
    }
}
