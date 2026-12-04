use super::super::lowering::{from_entry, token, truncated};
use super::super::{empty, path};
use crate::overlay::{
    FixedValue, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListAnycastIpLists",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("AnycastIpLists.Items")?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?],
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(truncated(
                    path,
                    "Marker",
                    "AnycastIpLists.NextMarker",
                    "AnycastIpLists.IsTruncated",
                )?),
                ..empty()
            },
        ),
        (
            "GetAnycastIpList",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("AnycastIpList")?),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                bind: [from_entry(path, path, "Id", "ListAnycastIpLists", "Id")?]
                    .into_iter()
                    .collect(),
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "ListCachePolicies",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("CachePolicyList.Items")?),
                exclude_from_hash: vec![path("CachePolicy.LastModifiedTime")?],
                fixed: [
                    (path("MaxItems")?, FixedValue::Integer(100)),
                    (path("Type")?, FixedValue::String("custom".to_owned())),
                ]
                .into_iter()
                .collect(),
                identity: Some(Identity::Key(vec![path("CachePolicy.Id")?])),
                paginator: Some(token(path, "Marker", "CachePolicyList.NextMarker")?),
                ..empty()
            },
        ),
        (
            "ListCloudFrontOriginAccessIdentities",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse(
                    "CloudFrontOriginAccessIdentityList.Items",
                )?),
                page_size: Some(100),
                identity: Some(Identity::Key(vec![path("Id")?])),
                paginator: Some(truncated(
                    path,
                    "Marker",
                    "CloudFrontOriginAccessIdentityList.NextMarker",
                    "CloudFrontOriginAccessIdentityList.IsTruncated",
                )?),
                ..empty()
            },
        ),
        (
            "ListConnectionGroups",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("ConnectionGroups")?),
                page_size: Some(100),
                exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?],
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(token(path, "Marker", "NextMarker")?),
                ..empty()
            },
        ),
        (
            "GetConnectionGroup",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("ConnectionGroup")?),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                tags: Some(path("Tags.Items")?),
                bind: [from_entry(
                    path,
                    path,
                    "Identifier",
                    "ListConnectionGroups",
                    "Id",
                )?]
                .into_iter()
                .collect(),
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "ListContinuousDeploymentPolicies",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("ContinuousDeploymentPolicyList.Items")?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                exclude_from_hash: vec![path("ContinuousDeploymentPolicy.LastModifiedTime")?],
                identity: Some(Identity::Key(vec![path("ContinuousDeploymentPolicy.Id")?])),
                paginator: Some(token(
                    path,
                    "Marker",
                    "ContinuousDeploymentPolicyList.NextMarker",
                )?),
                ..empty()
            },
        ),
        (
            "ListDistributionTenants",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("DistributionTenantList")?),
                page_size: Some(100),
                exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?],
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(token(path, "Marker", "NextMarker")?),
                ..empty()
            },
        ),
        (
            "ListFieldLevelEncryptionConfigs",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("FieldLevelEncryptionList.Items")?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                identity: Some(Identity::Key(vec![path("Id")?])),
                paginator: Some(token(
                    path,
                    "Marker",
                    "FieldLevelEncryptionList.NextMarker",
                )?),
                ..empty()
            },
        ),
        (
            "ListFieldLevelEncryptionProfiles",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse(
                    "FieldLevelEncryptionProfileList.Items",
                )?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                identity: Some(Identity::Key(vec![path("Id")?])),
                paginator: Some(token(
                    path,
                    "Marker",
                    "FieldLevelEncryptionProfileList.NextMarker",
                )?),
                ..empty()
            },
        ),
        (
            "ListFunctions",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("FunctionList.Items")?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                exclude_from_hash: vec![path("FunctionMetadata.LastModifiedTime")?],
                identity: Some(Identity::Key(vec![
                    path("FunctionMetadata.FunctionARN")?,
                    path("FunctionMetadata.Stage")?,
                ])),
                paginator: Some(token(path, "Marker", "FunctionList.NextMarker")?),
                ..empty()
            },
        ),
        (
            "ListKeyGroups",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("KeyGroupList.Items")?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                exclude_from_hash: vec![path("KeyGroup.LastModifiedTime")?],
                identity: Some(Identity::Key(vec![path("KeyGroup.Id")?])),
                paginator: Some(token(path, "Marker", "KeyGroupList.NextMarker")?),
                ..empty()
            },
        ),
        (
            "ListKeyValueStores",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("KeyValueStoreList.Items")?),
                page_size: Some(100),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                identity: Some(Identity::Arn(path("ARN")?)),
                paginator: Some(token(path, "Marker", "KeyValueStoreList.NextMarker")?),
                ..empty()
            },
        ),
        (
            "ListOriginAccessControls",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("OriginAccessControlList.Items")?),
                page_size: Some(100),
                identity: Some(Identity::Key(vec![path("Id")?])),
                paginator: Some(truncated(
                    path,
                    "Marker",
                    "OriginAccessControlList.NextMarker",
                    "OriginAccessControlList.IsTruncated",
                )?),
                ..empty()
            },
        ),
        (
            "ListOriginRequestPolicies",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("OriginRequestPolicyList.Items")?),
                exclude_from_hash: vec![path("OriginRequestPolicy.LastModifiedTime")?],
                fixed: [
                    (path("MaxItems")?, FixedValue::Integer(100)),
                    (path("Type")?, FixedValue::String("custom".to_owned())),
                ]
                .into_iter()
                .collect(),
                identity: Some(Identity::Key(vec![path("OriginRequestPolicy.Id")?])),
                paginator: Some(token(path, "Marker", "OriginRequestPolicyList.NextMarker")?),
                ..empty()
            },
        ),
        (
            "ListRealtimeLogConfigs",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("RealtimeLogConfigs.Items")?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                identity: Some(Identity::Arn(path("ARN")?)),
                paginator: Some(truncated(
                    path,
                    "Marker",
                    "RealtimeLogConfigs.NextMarker",
                    "RealtimeLogConfigs.IsTruncated",
                )?),
                ..empty()
            },
        ),
        (
            "ListResponseHeadersPolicies",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("ResponseHeadersPolicyList.Items")?),
                exclude_from_hash: vec![path("ResponseHeadersPolicy.LastModifiedTime")?],
                fixed: [
                    (path("MaxItems")?, FixedValue::Integer(100)),
                    (path("Type")?, FixedValue::String("custom".to_owned())),
                ]
                .into_iter()
                .collect(),
                identity: Some(Identity::Key(vec![path("ResponseHeadersPolicy.Id")?])),
                paginator: Some(token(
                    path,
                    "Marker",
                    "ResponseHeadersPolicyList.NextMarker",
                )?),
                ..empty()
            },
        ),
        (
            "ListStreamingDistributions",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("StreamingDistributionList.Items")?),
                page_size: Some(100),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                identity: Some(Identity::Arn(path("ARN")?)),
                paginator: Some(truncated(
                    path,
                    "Marker",
                    "StreamingDistributionList.NextMarker",
                    "StreamingDistributionList.IsTruncated",
                )?),
                ..empty()
            },
        ),
        (
            "GetStreamingDistribution",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("StreamingDistribution")?),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                bind: [from_entry(
                    path,
                    path,
                    "Id",
                    "ListStreamingDistributions",
                    "Id",
                )?]
                .into_iter()
                .collect(),
                identity: Some(Identity::Arn(path("ARN")?)),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "ListTrustStores",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("TrustStoreList")?),
                page_size: Some(100),
                exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?],
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(token(path, "Marker", "NextMarker")?),
                ..empty()
            },
        ),
    ])
}
