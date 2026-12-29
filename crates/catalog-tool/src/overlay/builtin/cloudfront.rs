use super::lowering::{arn, cursor, from_binding, keys, operations, plan, truncated};
use super::path;
use crate::overlay::{
    ExecutionBranch, FixedValue, MemberPath, NameError, Paginator, Scope, TokenPair,
};
use std::collections::BTreeMap;

super::lowering::reviewed_service! {
    "cloudfront", "2026-11-15", "Automated Sol model review; no human approval";
    plans operations! {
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
        "GetTrustStore" => plan!(Expand Account "TrustStore", arn("Arn")?, Paginator::None,
            exclude_from_hash: vec![path("LastModifiedTime")?],
            bind: from_binding("Identifier", "ListTrustStores", "Id")?),
        "ListVpcOrigins" => plan!(Enumerate Account "VpcOriginList.Items", arn("Arn")?, Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("VpcOriginList.NextMarker")?,
                        optional: false,
                    }],
                    truncated: Some(path("VpcOriginList.IsTruncated")?),
                },
            fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
            exclude_from_hash: vec![path("LastModifiedTime")?]),
        "GetVpcOrigin" => plan!(Expand Account "VpcOrigin", arn("Arn")?, Paginator::None,
            exclude_from_hash: vec![path("LastModifiedTime")?],
            bind: from_binding("Id", "ListVpcOrigins", "Id")?),
        "GetDistribution" => plan!(Expand Account "Distribution", arn("ARN")?, Paginator::None,
            exclude_response_members: vec![
                path(
                        "Distribution.DistributionConfig.Origins.Items.CustomHeaders.Items.HeaderValue",
                    )?,
                path("Distribution.DistributionConfig.Comment")?,
                path(
                        "Distribution.DistributionConfig.TenantConfig.ParameterDefinitions.Definition.StringSchema.Comment",
                    )?,
                path(
                        "Distribution.DistributionConfig.TenantConfig.ParameterDefinitions.Definition.StringSchema.DefaultValue",
                    )?,
            ],
            bind: from_binding("Id", "ListDistributions", "Id")?),
        "ListDistributions" => plan!(
            Enumerate Account "DistributionList.Items", arn("ARN")?, truncated(path, "Marker", "DistributionList.NextMarker", "DistributionList.IsTruncated")?,
            exclude_response_members: vec![
                path("DistributionList.Items.Origins.Items.CustomHeaders.Items.HeaderValue")?,
                path("DistributionList.Items.Comment")?,
                ]),
        "ListConnectionFunctions" => plan!(
            Enumerate Account "ConnectionFunctions", keys(&["Id", "Stage"])?, cursor("Marker", "NextMarker")?,
            fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                .into_iter()
                .collect(),
            branches: connection_function_branches()?,
            exclude_from_hash: vec![path("LastModifiedTime")?]),
    }?;
    deny {
        Content => [
            GetConnectionFunction, GetFunction,
        ],
        ReferenceData => [
            ListConflictingAliases, ListDomainConflicts, VerifyDnsConfiguration,
        ],
        Secret => [
            GetDistributionConfig, GetManagedCertificateDetails, GetPublicKey, GetPublicKeyConfig,
            ListPublicKeys,
        ],
    }
    defer {
        "DescribeConnectionFunction" => "Metadata only, not code, but its Identifier and Stage require a complete stage-aware ListConnectionFunctions source; that source has undocumented unfiltered-stage behavior.",
        "DescribeFunction" => "Returns FunctionSummary already included by unfiltered ListFunctions; the extra ETag is revision metadata, not additional configuration.",
        "DescribeKeyValueStore" => "Returns the same KeyValueStore metadata as ListKeyValueStores plus ETag; no store contents or additional configuration is needed.",
        "GetCachePolicy" => "Custom CachePolicy including its configuration is already present in ListCachePolicies; Get adds only ETag. Managed policy enumeration remains reference data.",
        "GetCachePolicyConfig" => "CachePolicyConfig is already nested in ListCachePolicies.CachePolicyList.Items.CachePolicy; this config-only result lacks its own policy ID and adds only ETag.",
        "GetCloudFrontOriginAccessIdentity" => "ListCloudFrontOriginAccessIdentities already supplies Id, S3CanonicalUserId and Comment; Get adds creation CallerReference and ETag, not additional current configuration.",
        "GetCloudFrontOriginAccessIdentityConfig" => "Comment is already included in ListCloudFrontOriginAccessIdentities; config-only output adds creation CallerReference and ETag but has no identity ID.",
        "GetConnectionGroupByRoutingEndpoint" => "RoutingEndpoint lookup returns the same ConnectionGroup as the reviewed GetConnectionGroup bound by Id; no separate lookup is necessary.",
        "GetContinuousDeploymentPolicy" => "Complete ContinuousDeploymentPolicyConfig is already returned by ListContinuousDeploymentPolicies; Get adds only ETag.",
        "GetContinuousDeploymentPolicyConfig" => "Config is already in ListContinuousDeploymentPolicies; config-only output lacks policy ID and adds only ETag.",
        "GetDistributionTenant" => "Unlike ListDistributionTenants summaries, this result includes Parameters.Value. Safe collection requires reviewed pre-persistence projection of tenant parameter values, not hash exclusion.",
        "GetDistributionTenantByDomain" => "Domain lookup returns DistributionTenant.Parameters.Value like GetDistributionTenant; do not persist unreviewed parameter values through an alternate lookup.",
        "GetFieldLevelEncryption" => "ListFieldLevelEncryptionConfigs already includes QueryArgProfileConfig and ContentTypeProfileConfig; Get adds creation CallerReference and ETag.",
        "GetFieldLevelEncryptionConfig" => "Config is already represented by ListFieldLevelEncryptionConfigs; config-only result has no encryption-config ID and adds creation CallerReference and ETag.",
        "GetFieldLevelEncryptionProfile" => "ListFieldLevelEncryptionProfiles already includes Name, EncryptionEntities and Comment; Get adds creation CallerReference and ETag, not key material.",
        "GetFieldLevelEncryptionProfileConfig" => "Profile config is already represented by ListFieldLevelEncryptionProfiles; config-only result lacks profile ID and adds creation CallerReference and ETag.",
        "GetInvalidation" => "Requires DistributionId and invalidation Id. ListInvalidations cannot safely obtain a distribution source while ListDistributions exposes origin-header secrets; nested parent identity must survive invalidation enumeration.",
        "GetInvalidationForDistributionTenant" => "Requires DistributionTenantId plus invalidation Id; ListInvalidationsForDistributionTenant results omit tenant identity. Generic request-context identity and correlated parent bindings are needed.",
        "GetKeyGroup" => "ListKeyGroups already includes KeyGroupConfig with public-key IDs, not encoded keys; Get adds only ETag.",
        "GetKeyGroupConfig" => "KeyGroupConfig is already nested in ListKeyGroups; config-only result has no key-group ID and adds only ETag.",
        "GetMonitoringSubscription" => "Requires DistributionId from a safe distribution inventory, currently secret-denied. Output MonitoringSubscription has no distribution identity; request-context identity is required.",
        "GetOriginAccessControl" => "ListOriginAccessControls already returns Name, Description, SigningProtocol, SigningBehavior and OriginAccessControlOriginType; Get adds only ETag and a wrapper.",
        "GetOriginAccessControlConfig" => "Configuration fields are already in ListOriginAccessControls; config-only result lacks control ID and adds only ETag.",
        "GetOriginRequestPolicy" => "Custom OriginRequestPolicyConfig is already returned by ListOriginRequestPolicies; Get adds only ETag. Managed policies remain reference data.",
        "GetOriginRequestPolicyConfig" => "Config is already nested in ListOriginRequestPolicies; config-only result lacks policy ID and adds only ETag.",
        "GetRealtimeLogConfig" => "ListRealtimeLogConfigs already returns ARN, Name, SamplingRate, EndPoints and Fields. This POST lookup adds no configuration and must not be confused with fetching log contents.",
        "GetResourcePolicy" => "Requires ResourceArn of an owned shared resource. Complete inventory needs a union of eligible owned-resource parents and ownership filtering; current bind selects one operation and cannot express that union.",
        "GetResponseHeadersPolicy" => "Custom ResponseHeadersPolicyConfig is already returned by ListResponseHeadersPolicies; Get adds only ETag. Managed policies remain reference data.",
        "GetResponseHeadersPolicyConfig" => "Config is already nested in ListResponseHeadersPolicies; config-only result lacks policy ID and adds only ETag.",
        "GetStreamingDistributionConfig" => "GetStreamingDistribution already returns StreamingDistributionConfig and an ARN-bound identity; config-only result adds no configuration and lacks its distribution ID.",
        "ListDistributionTenantsByCustomization" => "Filtered WebACLArn or CertificateArn lookup returns the same DistributionTenantSummary records as unfiltered ListDistributionTenants; no additional inventory is produced.",
        "ListDistributionsByAnycastIpListId" => "Filtered subset of ListDistributions, which already enumerates every distribution with secret exclusions; per-anycast-list fan-out adds calls without new inventory.",
        "ListDistributionsByCachePolicyId" => "Returns scalar DistributionIdList.Items, not full distributions. Generic scalar-item identity plus a relation to the bound CachePolicyId is needed; overlay identity paths cannot name the scalar item itself.",
        "ListDistributionsByConnectionFunction" => "ConnectionFunctionIdentifier needs the ListConnectionFunctions parent, which is deferred. The filtered set is a subset of ListDistributions, which already enumerates every distribution with exclusions.",
        "ListDistributionsByConnectionMode" => "ConnectionMode is an enum (direct, tenant-only) and a single fixed input cannot fan out both values. The filtered set is a subset of ListDistributions, which already enumerates every distribution with exclusions.",
        "ListDistributionsByKeyGroup" => "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound KeyGroupId rather than treating IDs as independent configuration.",
        "ListDistributionsByOriginRequestPolicyId" => "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound OriginRequestPolicyId. No origin-header secret is returned by this ID-only operation.",
        "ListDistributionsByOwnedResource" => "DistributionIdOwnerList returns Id and OwnerAccountId for a ResourceArn, including cross-account consumers. Need eligible owned-resource parent union and cross-account relation targeting; one parent binding would silently narrow coverage.",
        "ListDistributionsByRealtimeLogConfig" => "Filtered subset of ListDistributions, which already enumerates every distribution with secret exclusions; per-realtime-log-config fan-out adds calls without new inventory.",
        "ListDistributionsByResponseHeadersPolicyId" => "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound ResponseHeadersPolicyId.",
        "ListDistributionsByTrustStore" => "Filtered subset of ListDistributions, which already enumerates every distribution with secret exclusions; per-trust-store fan-out adds calls without new inventory.",
        "ListDistributionsByVpcOriginId" => "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound VpcOriginId, including resource-sharing account semantics.",
        "ListDistributionsByWebACLId" => "WebACLId is a WAF web ACL identifier with no modeled parent list in this catalog. The filtered set is a subset of ListDistributions, which already enumerates every distribution with exclusions.",
        "ListInvalidations" => "Requires DistributionId from currently secret-denied ListDistributions. Summary items contain Id, Status and CreateTime but omit parent distribution identity.",
        "ListInvalidationsForDistributionTenant" => "Can obtain tenant Id from ListDistributionTenants, but InvalidationList.Items omit that tenant Id. Need request-context composite identity to distinguish invalidations scoped to different tenants.",
        "ListTagsForResource" => "Requires Resource ARN across heterogeneous eligible CloudFront kinds. Tags output omits the resource ARN; need multi-source bindings and request-context identity/tag attachment, not independent tag resources.",
    }
}

fn connection_function_branches() -> Result<Vec<ExecutionBranch>, NameError> {
    ["DEVELOPMENT", "LIVE"]
        .into_iter()
        .map(|stage| {
            Ok(ExecutionBranch {
                discriminator: stage.to_owned(),
                fixed: [(path("Stage")?, FixedValue::String(stage.to_owned()))]
                    .into_iter()
                    .collect(),
                bind: Default::default(),
                emission: None,
                row_policy: None,
                scope: Scope::Account,
                request_region: None,
            })
        })
        .collect()
}

fn max_items() -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    Ok([(path("MaxItems")?, FixedValue::Integer(100))].into())
}

fn custom_policies() -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    let mut inputs = max_items()?;
    inputs.insert(path("Type")?, FixedValue::String("custom".to_owned()));
    Ok(inputs)
}
