use super::{CloudFormationTemplateCapture, ConfigComparisonError};
use crate::iac::declared_config::{
    DeclaredConfigPreview, DeclaredConfigPreviewError, DeclaredConfigPreviewInput,
    DeclaredIdentityAuthority,
};
use crate::snapshot::s05::Endpoint;
use inventory_core::inventory::{AccountId, Region};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) enum DeploymentScopeDecision {
    Matches,
    Mismatch,
    Unbound,
    Invalid,
}

pub(super) enum DeclaredEnvironment {
    Missing,
    Scope(AccountId, Region),
    Invalid,
}

enum SourceArnScope {
    Absent,
    Bound(AccountId, Region),
    Invalid,
}

pub(super) fn declaration_scope_decision(
    preview: &DeclaredConfigPreview,
    input: &Option<DeclaredConfigPreviewInput<'_>>,
    capture: Option<&CloudFormationTemplateCapture>,
    cdk_scopes: Option<&BTreeMap<String, DeclaredEnvironment>>,
    endpoint: &Endpoint<'_>,
) -> DeploymentScopeDecision {
    if let Some(present_capture) = capture {
        return compare_scope(&present_capture.account, &present_capture.region, endpoint);
    }
    let declared = cdk_environment(preview, input, cdk_scopes);
    if matches!(declared, EnvironmentDecision::Invalid) {
        return DeploymentScopeDecision::Invalid;
    }
    let declared = scoped_environment(preview, input, endpoint, declared);
    match declared {
        EnvironmentDecision::Bound(account, region) => compare_scope(&account, &region, endpoint),
        EnvironmentDecision::Unbound => DeploymentScopeDecision::Unbound,
        EnvironmentDecision::Invalid => DeploymentScopeDecision::Invalid,
    }
}

enum EnvironmentDecision {
    Bound(AccountId, Region),
    Unbound,
    Invalid,
}

fn scoped_environment(
    preview: &DeclaredConfigPreview,
    input: &Option<DeclaredConfigPreviewInput<'_>>,
    endpoint: &Endpoint<'_>,
    declared: EnvironmentDecision,
) -> EnvironmentDecision {
    if matches!(input, Some(DeclaredConfigPreviewInput::CloudFormation(_))) {
        return declared;
    }
    match source_arn_scope(preview, endpoint) {
        SourceArnScope::Bound(account, region) => {
            if declared_scope_conflict(&declared, &account, &region) {
                return EnvironmentDecision::Invalid;
            }
            EnvironmentDecision::Bound(account, region)
        }
        SourceArnScope::Invalid => EnvironmentDecision::Invalid,
        SourceArnScope::Absent => declared,
    }
}

fn declared_scope_conflict(
    declared: &EnvironmentDecision,
    account: &AccountId,
    region: &Region,
) -> bool {
    match declared {
        EnvironmentDecision::Bound(declared_account, declared_region) => {
            declared_account != account || declared_region != region
        }
        EnvironmentDecision::Unbound | EnvironmentDecision::Invalid => false,
    }
}

fn cdk_environment(
    preview: &DeclaredConfigPreview,
    input: &Option<DeclaredConfigPreviewInput<'_>>,
    scopes: Option<&BTreeMap<String, DeclaredEnvironment>>,
) -> EnvironmentDecision {
    let Some(DeclaredConfigPreviewInput::Cdk { .. }) = input else {
        return EnvironmentDecision::Unbound;
    };
    let Some(present_scopes) = scopes else {
        return EnvironmentDecision::Unbound;
    };
    let Some((artifact_id, _)) = preview.declaration_id().split_once('/') else {
        return EnvironmentDecision::Invalid;
    };
    match present_scopes.get(artifact_id) {
        Some(DeclaredEnvironment::Scope(account, region)) => {
            EnvironmentDecision::Bound(account.clone(), region.clone())
        }
        Some(DeclaredEnvironment::Invalid) => EnvironmentDecision::Invalid,
        Some(DeclaredEnvironment::Missing) | None => EnvironmentDecision::Unbound,
    }
}

fn compare_scope(
    account: &AccountId,
    region: &Region,
    endpoint: &Endpoint<'_>,
) -> DeploymentScopeDecision {
    if account.as_str() == endpoint.account() && region.as_str() == endpoint.region() {
        DeploymentScopeDecision::Matches
    } else {
        DeploymentScopeDecision::Mismatch
    }
}

fn source_arn_scope(preview: &DeclaredConfigPreview, endpoint: &Endpoint<'_>) -> SourceArnScope {
    let authority = preview.identity().authority();
    let id = match authority {
        DeclaredIdentityAuthority::TerraformManagedId(id)
        | DeclaredIdentityAuthority::OpenTofuManagedId(id)
        | DeclaredIdentityAuthority::PulumiCustomId(id) => id.as_str(),
        DeclaredIdentityAuthority::CloudFormationPhysicalId(_)
        | DeclaredIdentityAuthority::CdkPhysicalId(_)
        | DeclaredIdentityAuthority::Missing
        | DeclaredIdentityAuthority::Invalid
        | DeclaredIdentityAuthority::NonDeployable => return SourceArnScope::Absent,
    };
    if !id.starts_with("arn:") {
        return SourceArnScope::Absent;
    }
    let Some((partition, service, region, account, resource)) = parse_arn(id) else {
        return SourceArnScope::Invalid;
    };
    if !valid_arn_partition_region(partition, region)
        || resource.is_empty()
        || resource.chars().any(char::is_control)
        || !super::identity::resource_type_matches_kind(
            preview.configuration().resource_type(),
            endpoint.kind(),
        )
        || arn_service_for_kind(endpoint.kind()) != Some(service)
    {
        return SourceArnScope::Invalid;
    }
    let (Ok(parsed_account), Ok(parsed_region)) =
        (AccountId::parse(account), Region::parse(region))
    else {
        return SourceArnScope::Invalid;
    };
    if matches!(parsed_region, Region::Global) {
        return SourceArnScope::Invalid;
    }
    SourceArnScope::Bound(parsed_account, parsed_region)
}

fn parse_arn(value: &str) -> Option<(&str, &str, &str, &str, &str)> {
    let mut fields = value.splitn(6, ':');
    let (Some("arn"), Some(partition), Some(service), Some(region), Some(account), Some(resource)) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) else {
        return None;
    };
    fields
        .next()
        .is_none()
        .then_some((partition, service, region, account, resource))
}

fn valid_arn_partition_region(partition: &str, region: &str) -> bool {
    match partition {
        "aws" => {
            !region.starts_with("cn-")
                && !region.starts_with("us-gov-")
                && !region.starts_with("us-iso")
                && !region.starts_with("eu-isoe")
        }
        "aws-us-gov" => region.starts_with("us-gov-"),
        "aws-cn" => region.starts_with("cn-"),
        "aws-iso" => region.starts_with("us-iso-"),
        "aws-iso-b" => region.starts_with("us-isob-"),
        "aws-iso-e" => region.starts_with("eu-isoe-"),
        "aws-iso-f" => region.starts_with("us-isof-"),
        _ => false,
    }
}

fn arn_service_for_kind(kind: &str) -> Option<&str> {
    let (_, tail) = kind.split_once("::")?;
    let (service, _) = tail.split_once("::")?;
    Some(match service.to_ascii_lowercase().as_str() {
        "elasticloadbalancing" => "elasticloadbalancing",
        "iam" => "iam",
        "s3" => "s3",
        "ec2" => "ec2",
        "rds" => "rds",
        "sns" => "sns",
        "sqs" => "sqs",
        "lambda" => "lambda",
        "dynamodb" => "dynamodb",
        "cloudwatch" => "cloudwatch",
        "es" => "es",
        _ => return None,
    })
}

pub(super) fn parse_cdk_scope_facts(
    manifest: &[u8],
) -> Result<BTreeMap<String, DeclaredEnvironment>, ConfigComparisonError> {
    let root = super::super::evidence_json::decode(manifest)
        .map_err(|_| ConfigComparisonError::Preview(DeclaredConfigPreviewError::MalformedSource))?;
    let artifacts =
        root.get("artifacts")
            .and_then(Value::as_object)
            .ok_or(ConfigComparisonError::Preview(
                DeclaredConfigPreviewError::MalformedSource,
            ))?;
    let mut scopes = BTreeMap::new();
    for (artifact_id, artifact) in artifacts {
        if artifact.get("type").and_then(Value::as_str) != Some("aws:cloudformation:stack") {
            continue;
        }
        let environment = match artifact.get("environment") {
            None => DeclaredEnvironment::Missing,
            Some(Value::String(value)) => parse_cdk_environment(value),
            Some(_) => DeclaredEnvironment::Invalid,
        };
        scopes.insert(artifact_id.clone(), environment);
    }
    Ok(scopes)
}

fn parse_cdk_environment(value: &str) -> DeclaredEnvironment {
    let Some(scope) = value.strip_prefix("aws://") else {
        return DeclaredEnvironment::Invalid;
    };
    let Some((account, region)) = scope.split_once('/') else {
        return DeclaredEnvironment::Invalid;
    };
    if region.contains('/') {
        return DeclaredEnvironment::Invalid;
    }
    match (AccountId::parse(account), Region::parse(region)) {
        (Ok(resolved_account), Ok(resolved_region))
            if !matches!(resolved_region, Region::Global) =>
        {
            DeclaredEnvironment::Scope(resolved_account, resolved_region)
        }
        _ => DeclaredEnvironment::Invalid,
    }
}
