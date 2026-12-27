use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan, truncated};
use super::super::path;
use crate::overlay::{FixedValue, MemberPath, NameError, OperationOverlay, Paginator};
use std::collections::BTreeMap;

fn max_items() -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    Ok([(path("MaxItems")?, FixedValue::Integer(100))].into())
}

fn custom_policies() -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    let mut inputs = max_items()?;
    inputs.insert(path("Type")?, FixedValue::String("custom".to_owned()));
    Ok(inputs)
}

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "ListAnycastIpLists" => plan!(
            Enumerate Account "AnycastIpLists.Items", arn("Arn")?,
            truncated(path, "Marker", "AnycastIpLists.NextMarker", "AnycastIpLists.IsTruncated")?,
            fixed: max_items()?,
            exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?]),
        "GetAnycastIpList" => plan!(
            Expand Account "AnycastIpList", arn("Arn")?,
            Paginator::None,
            exclude_from_hash: vec![path("LastModifiedTime")?],
            bind: from_binding("Id", "ListAnycastIpLists", "Id")?),
        "ListCachePolicies" => plan!(
            Enumerate Account "CachePolicyList.Items", keys(&["CachePolicy.Id"])?,
            cursor("Marker", "CachePolicyList.NextMarker")?,
            exclude_from_hash: vec![path("CachePolicy.LastModifiedTime")?],
            fixed: custom_policies()?),
        "ListCloudFrontOriginAccessIdentities" => plan!(
            Enumerate Account "CloudFrontOriginAccessIdentityList.Items", keys(&["Id"])?,
            truncated(path, "Marker", "CloudFrontOriginAccessIdentityList.NextMarker", "CloudFrontOriginAccessIdentityList.IsTruncated")?,
            page_size: Some(100)),
        "ListConnectionGroups" => plan!(
            Enumerate Account "ConnectionGroups", arn("Arn")?,
            cursor("Marker", "NextMarker")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?]),
        "GetConnectionGroup" => plan!(
            Expand Account "ConnectionGroup", arn("Arn")?,
            Paginator::None,
            exclude_from_hash: vec![path("LastModifiedTime")?],
            tags: Some(path("Tags.Items")?),
            bind: from_binding("Identifier", "ListConnectionGroups", "Id")?),
        "ListContinuousDeploymentPolicies" => plan!(
            Enumerate Account "ContinuousDeploymentPolicyList.Items", keys(&["ContinuousDeploymentPolicy.Id"])?,
            cursor("Marker", "ContinuousDeploymentPolicyList.NextMarker")?,
            fixed: max_items()?,
            exclude_from_hash: vec![path("ContinuousDeploymentPolicy.LastModifiedTime")?]),
        "ListDistributionTenants" => plan!(
            Enumerate Account "DistributionTenantList", arn("Arn")?,
            cursor("Marker", "NextMarker")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?]),
        "ListFieldLevelEncryptionConfigs" => plan!(
            Enumerate Account "FieldLevelEncryptionList.Items", keys(&["Id"])?,
            cursor("Marker", "FieldLevelEncryptionList.NextMarker")?,
            fixed: max_items()?,
            exclude_from_hash: vec![path("LastModifiedTime")?]),
        "ListFieldLevelEncryptionProfiles" => plan!(
            Enumerate Account "FieldLevelEncryptionProfileList.Items", keys(&["Id"])?,
            cursor("Marker", "FieldLevelEncryptionProfileList.NextMarker")?,
            fixed: max_items()?,
            exclude_from_hash: vec![path("LastModifiedTime")?]),
        "ListFunctions" => plan!(
            Enumerate Account "FunctionList.Items", keys(&["FunctionMetadata.FunctionARN", "FunctionMetadata.Stage"])?,
            cursor("Marker", "FunctionList.NextMarker")?,
            fixed: max_items()?,
            exclude_from_hash: vec![path("FunctionMetadata.LastModifiedTime")?]),
        "ListKeyGroups" => plan!(
            Enumerate Account "KeyGroupList.Items", keys(&["KeyGroup.Id"])?,
            cursor("Marker", "KeyGroupList.NextMarker")?,
            fixed: max_items()?,
            exclude_from_hash: vec![path("KeyGroup.LastModifiedTime")?]),
        "ListKeyValueStores" => plan!(
            Enumerate Account "KeyValueStoreList.Items", arn("ARN")?,
            cursor("Marker", "KeyValueStoreList.NextMarker")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("LastModifiedTime")?]),
        "ListOriginAccessControls" => plan!(
            Enumerate Account "OriginAccessControlList.Items", keys(&["Id"])?,
            truncated(path, "Marker", "OriginAccessControlList.NextMarker", "OriginAccessControlList.IsTruncated")?,
            page_size: Some(100)),
        "ListOriginRequestPolicies" => plan!(
            Enumerate Account "OriginRequestPolicyList.Items", keys(&["OriginRequestPolicy.Id"])?,
            cursor("Marker", "OriginRequestPolicyList.NextMarker")?,
            exclude_from_hash: vec![path("OriginRequestPolicy.LastModifiedTime")?],
            fixed: custom_policies()?),
        "ListRealtimeLogConfigs" => plan!(
            Enumerate Account "RealtimeLogConfigs.Items", arn("ARN")?,
            truncated(path, "Marker", "RealtimeLogConfigs.NextMarker", "RealtimeLogConfigs.IsTruncated")?,
            fixed: max_items()?),
        "ListResponseHeadersPolicies" => plan!(
            Enumerate Account "ResponseHeadersPolicyList.Items", keys(&["ResponseHeadersPolicy.Id"])?,
            cursor("Marker", "ResponseHeadersPolicyList.NextMarker")?,
            exclude_from_hash: vec![path("ResponseHeadersPolicy.LastModifiedTime")?],
            fixed: custom_policies()?),
        "ListStreamingDistributions" => plan!(
            Enumerate Account "StreamingDistributionList.Items", arn("ARN")?,
            truncated(path, "Marker", "StreamingDistributionList.NextMarker", "StreamingDistributionList.IsTruncated")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("LastModifiedTime")?]),
        "GetStreamingDistribution" => plan!(
            Expand Account "StreamingDistribution", arn("ARN")?,
            Paginator::None,
            exclude_from_hash: vec![path("LastModifiedTime")?],
            bind: from_binding("Id", "ListStreamingDistributions", "Id")?),
        "ListTrustStores" => plan!(
            Enumerate Account "TrustStoreList", arn("Arn")?,
            cursor("Marker", "NextMarker")?,
            page_size: Some(100),
            exclude_from_hash: vec![path("ETag")?, path("LastModifiedTime")?]),
    })
}
