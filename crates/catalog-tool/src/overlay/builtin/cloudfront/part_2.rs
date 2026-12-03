use super::super::lowering::{deferred, denied};
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("VerifyDnsConfiguration", denied(DenyReason::ReferenceData)),
        (
            "DescribeConnectionFunction",
            deferred(
                "Metadata only, not code, but its Identifier and Stage require a complete stage-aware ListConnectionFunctions source; that source has undocumented unfiltered-stage behavior.",
            ),
        ),
        (
            "DescribeFunction",
            deferred(
                "Returns FunctionSummary already included by unfiltered ListFunctions; the extra ETag is revision metadata, not additional configuration.",
            ),
        ),
        (
            "DescribeKeyValueStore",
            deferred(
                "Returns the same KeyValueStore metadata as ListKeyValueStores plus ETag; no store contents or additional configuration is needed.",
            ),
        ),
        (
            "GetCachePolicy",
            deferred(
                "Custom CachePolicy including its configuration is already present in ListCachePolicies; Get adds only ETag. Managed policy enumeration remains reference data.",
            ),
        ),
        (
            "GetCachePolicyConfig",
            deferred(
                "CachePolicyConfig is already nested in ListCachePolicies.CachePolicyList.Items.CachePolicy; this config-only result lacks its own policy ID and adds only ETag.",
            ),
        ),
        (
            "GetCloudFrontOriginAccessIdentity",
            deferred(
                "ListCloudFrontOriginAccessIdentities already supplies Id, S3CanonicalUserId and Comment; Get adds creation CallerReference and ETag, not additional current configuration.",
            ),
        ),
        (
            "GetCloudFrontOriginAccessIdentityConfig",
            deferred(
                "Comment is already included in ListCloudFrontOriginAccessIdentities; config-only output adds creation CallerReference and ETag but has no identity ID.",
            ),
        ),
        (
            "GetConnectionGroupByRoutingEndpoint",
            deferred(
                "RoutingEndpoint lookup returns the same ConnectionGroup as the reviewed GetConnectionGroup bound by Id; no separate lookup is necessary.",
            ),
        ),
        (
            "GetContinuousDeploymentPolicy",
            deferred(
                "Complete ContinuousDeploymentPolicyConfig is already returned by ListContinuousDeploymentPolicies; Get adds only ETag.",
            ),
        ),
        (
            "GetContinuousDeploymentPolicyConfig",
            deferred(
                "Config is already in ListContinuousDeploymentPolicies; config-only output lacks policy ID and adds only ETag.",
            ),
        ),
        (
            "GetDistributionTenant",
            deferred(
                "Unlike ListDistributionTenants summaries, this result includes Parameters.Value. Safe collection requires reviewed pre-persistence projection of tenant parameter values, not hash exclusion.",
            ),
        ),
        (
            "GetDistributionTenantByDomain",
            deferred(
                "Domain lookup returns DistributionTenant.Parameters.Value like GetDistributionTenant; do not persist unreviewed parameter values through an alternate lookup.",
            ),
        ),
        (
            "GetFieldLevelEncryption",
            deferred(
                "ListFieldLevelEncryptionConfigs already includes QueryArgProfileConfig and ContentTypeProfileConfig; Get adds creation CallerReference and ETag.",
            ),
        ),
        (
            "GetFieldLevelEncryptionConfig",
            deferred(
                "Config is already represented by ListFieldLevelEncryptionConfigs; config-only result has no encryption-config ID and adds creation CallerReference and ETag.",
            ),
        ),
        (
            "GetFieldLevelEncryptionProfile",
            deferred(
                "ListFieldLevelEncryptionProfiles already includes Name, EncryptionEntities and Comment; Get adds creation CallerReference and ETag, not key material.",
            ),
        ),
        (
            "GetFieldLevelEncryptionProfileConfig",
            deferred(
                "Profile config is already represented by ListFieldLevelEncryptionProfiles; config-only result lacks profile ID and adds creation CallerReference and ETag.",
            ),
        ),
        (
            "GetInvalidation",
            deferred(
                "Requires DistributionId and invalidation Id. ListInvalidations cannot safely obtain a distribution source while ListDistributions exposes origin-header secrets; nested parent identity must survive invalidation enumeration.",
            ),
        ),
        (
            "GetInvalidationForDistributionTenant",
            deferred(
                "Requires DistributionTenantId plus invalidation Id; ListInvalidationsForDistributionTenant results omit tenant identity. Generic request-context identity and correlated parent bindings are needed.",
            ),
        ),
        (
            "GetKeyGroup",
            deferred(
                "ListKeyGroups already includes KeyGroupConfig with public-key IDs, not encoded keys; Get adds only ETag.",
            ),
        ),
    ])
}
