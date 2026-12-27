mod part_0;
mod part_1;
mod part_3;
use crate::overlay::{NameError, ServiceOverlay};

use super::lowering::{deferrals, reviewed};
use crate::classes::DenyReason;

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "cloudfront",
        "2026-11-15",
        "Automated Sol model review; no human approval",
        &[part_0::operations, part_1::operations, part_3::operations],
        &[
            (
                DenyReason::Content,
                &["GetConnectionFunction", "GetFunction"],
            ),
            (
                DenyReason::ReferenceData,
                &[
                    "ListConflictingAliases",
                    "ListDomainConflicts",
                    "VerifyDnsConfiguration",
                ],
            ),
            (
                DenyReason::Secret,
                &[
                    "GetDistributionConfig",
                    "GetManagedCertificateDetails",
                    "GetPublicKey",
                    "GetPublicKeyConfig",
                    "ListPublicKeys",
                ],
            ),
        ],
        deferrals! {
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
        },
    )
}
