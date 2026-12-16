use inventory_core::inventory::Region;
use serde_json::Value;
use thiserror::Error;

mod decision;

pub use decision::stack_id_has_text;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StackId(String);

impl StackId {
    pub fn parse(value: &str) -> Result<Self, StackParseError> {
        Self::parse_for_region(value, "")
    }

    fn parse_for_region(value: &str, region: &str) -> Result<Self, StackParseError> {
        if !decision::stack_id_has_text(value) || !valid_stack_arn(value, region) {
            return Err(StackParseError::MalformedStackId);
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StackStatus {
    CreateInProgress,
    CreateFailed,
    CreateComplete,
    RollbackInProgress,
    RollbackFailed,
    RollbackComplete,
    DeleteInProgress,
    DeleteFailed,
    DeleteComplete,
    UpdateInProgress,
    UpdateCompleteCleanupInProgress,
    UpdateComplete,
    UpdateFailed,
    UpdateRollbackInProgress,
    UpdateRollbackFailed,
    UpdateRollbackCompleteCleanupInProgress,
    UpdateRollbackComplete,
    ReviewInProgress,
    ImportInProgress,
    ImportComplete,
    ImportRollbackInProgress,
    ImportRollbackFailed,
    ImportRollbackComplete,
    Unknown(String),
}

impl StackStatus {
    fn parse(value: &str) -> Self {
        match value {
            "CREATE_IN_PROGRESS" => Self::CreateInProgress,
            "CREATE_FAILED" => Self::CreateFailed,
            "CREATE_COMPLETE" => Self::CreateComplete,
            "ROLLBACK_IN_PROGRESS" => Self::RollbackInProgress,
            "ROLLBACK_FAILED" => Self::RollbackFailed,
            "ROLLBACK_COMPLETE" => Self::RollbackComplete,
            "DELETE_IN_PROGRESS" => Self::DeleteInProgress,
            "DELETE_FAILED" => Self::DeleteFailed,
            "DELETE_COMPLETE" => Self::DeleteComplete,
            "UPDATE_IN_PROGRESS" => Self::UpdateInProgress,
            "UPDATE_COMPLETE_CLEANUP_IN_PROGRESS" => Self::UpdateCompleteCleanupInProgress,
            "UPDATE_COMPLETE" => Self::UpdateComplete,
            "UPDATE_FAILED" => Self::UpdateFailed,
            "UPDATE_ROLLBACK_IN_PROGRESS" => Self::UpdateRollbackInProgress,
            "UPDATE_ROLLBACK_FAILED" => Self::UpdateRollbackFailed,
            "UPDATE_ROLLBACK_COMPLETE_CLEANUP_IN_PROGRESS" => {
                Self::UpdateRollbackCompleteCleanupInProgress
            }
            "UPDATE_ROLLBACK_COMPLETE" => Self::UpdateRollbackComplete,
            "REVIEW_IN_PROGRESS" => Self::ReviewInProgress,
            "IMPORT_IN_PROGRESS" => Self::ImportInProgress,
            "IMPORT_COMPLETE" => Self::ImportComplete,
            "IMPORT_ROLLBACK_IN_PROGRESS" => Self::ImportRollbackInProgress,
            "IMPORT_ROLLBACK_FAILED" => Self::ImportRollbackFailed,
            "IMPORT_ROLLBACK_COMPLETE" => Self::ImportRollbackComplete,
            other => Self::Unknown(other.to_owned()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackEvidence {
    pub stack_id: CapturedField,
    pub status: CapturedField,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapturedField {
    Present,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StackRecord {
    pub stack_id: StackId,
    pub region: Region,
    pub status: StackStatus,
    pub evidence: StackEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum StackParseError {
    #[error("stack record is not a JSON object")]
    NotObject,
    #[error("stack ID is absent")]
    MissingStackId,
    #[error("stack ID is malformed")]
    MalformedStackId,
    #[error("stack status is absent or is not a string")]
    MissingOrInvalidStatus,
}

pub fn parse_stack(record: &Value, region: Region) -> Result<StackRecord, StackParseError> {
    let object = record.as_object().ok_or(StackParseError::NotObject)?;
    let id_value = object
        .get("StackId")
        .ok_or(StackParseError::MissingStackId)?;
    let raw_id = id_value.as_str().ok_or(StackParseError::MalformedStackId)?;
    let stack_id = StackId::parse_for_region(raw_id, region.as_str())?;
    let raw_status = object
        .get("StackStatus")
        .and_then(Value::as_str)
        .ok_or(StackParseError::MissingOrInvalidStatus)?;
    Ok(StackRecord {
        stack_id,
        region,
        status: StackStatus::parse(raw_status),
        evidence: StackEvidence {
            stack_id: CapturedField::Present,
            status: CapturedField::Present,
        },
    })
}

fn valid_stack_arn(value: &str, expected_region: &str) -> bool {
    if value.len() > 1024 || value.chars().any(char::is_control) {
        return false;
    }
    let mut arn = value.splitn(6, ':');
    let (prefix, partition, service, region, account, resource) = match (
        arn.next(),
        arn.next(),
        arn.next(),
        arn.next(),
        arn.next(),
        arn.next(),
    ) {
        (
            Some(prefix),
            Some(partition),
            Some(service),
            Some(region),
            Some(account),
            Some(resource),
        ) => (prefix, partition, service, region, account, resource),
        _ => return false,
    };
    let mut resource_parts = resource.split('/');
    let (kind, name, uuid) = match (
        resource_parts.next(),
        resource_parts.next(),
        resource_parts.next(),
    ) {
        (Some(kind), Some(name), Some(uuid)) if resource_parts.next().is_none() => {
            (kind, name, uuid)
        }
        _ => return false,
    };
    prefix == "arn"
        && (partition == "aws" || partition.starts_with("aws-"))
        && service == "cloudformation"
        && !region.is_empty()
        && (expected_region.is_empty() || region == expected_region)
        && account.len() == 12
        && account.bytes().all(|byte| byte.is_ascii_digit())
        && kind == "stack"
        && !name.is_empty()
        && !uuid.is_empty()
}

#[cfg(kani)]
mod proofs {
    use super::{StackId, StackParseError, StackStatus, parse_stack};
    use inventory_core::inventory::Region;
    use serde_json::json;

    fn test_region() -> Region {
        match Region::parse("us-east-1") {
            Ok(region) => region,
            Err(_) => Region::Global,
        }
    }

    #[kani::proof]
    fn stack_parser_preserves_captured_identity_and_terminal_status() {
        let id = "arn:aws:cloudformation:us-east-1:111122223333:stack/app/id";
        let parsed = parse_stack(
            &json!({"StackId": id, "StackStatus": "DELETE_COMPLETE"}),
            test_region(),
        );
        kani::cover!(parsed.is_ok(), "terminal stack status is parseable");
        assert_eq!(
            parsed.map(|record| record.stack_id.as_str().to_owned()),
            Ok(id.to_owned())
        );
        assert_eq!(
            parsed.map(|record| record.status),
            Ok(StackStatus::DeleteComplete)
        );
    }

    #[kani::proof]
    fn stack_parser_rejects_missing_id_without_name_fallback() {
        let parsed = parse_stack(
            &json!({"StackName": "app", "StackStatus": "CREATE_COMPLETE"}),
            test_region(),
        );
        kani::cover!(
            parsed == Err(StackParseError::MissingStackId),
            "missing ID rejection reachable"
        );
        assert_eq!(parsed, Err(StackParseError::MissingStackId));
        assert_eq!(
            StackId::parse("app"),
            Err(StackParseError::MalformedStackId)
        );
    }
}
