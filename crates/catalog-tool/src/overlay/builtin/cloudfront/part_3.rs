use super::super::lowering::deferred;
use super::super::{empty, path};
use crate::overlay::{
    FixedValue, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass, Paginator,
    Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetKeyGroupConfig",
            deferred(
                "KeyGroupConfig is already nested in ListKeyGroups; config-only result has no key-group ID and adds only ETag.",
            ),
        ),
        (
            "GetMonitoringSubscription",
            deferred(
                "Requires DistributionId from a safe distribution inventory, currently secret-denied. Output MonitoringSubscription has no distribution identity; request-context identity is required.",
            ),
        ),
        (
            "GetOriginAccessControl",
            deferred(
                "ListOriginAccessControls already returns Name, Description, SigningProtocol, SigningBehavior and OriginAccessControlOriginType; Get adds only ETag and a wrapper.",
            ),
        ),
        (
            "GetOriginAccessControlConfig",
            deferred(
                "Configuration fields are already in ListOriginAccessControls; config-only result lacks control ID and adds only ETag.",
            ),
        ),
        (
            "GetOriginRequestPolicy",
            deferred(
                "Custom OriginRequestPolicyConfig is already returned by ListOriginRequestPolicies; Get adds only ETag. Managed policies remain reference data.",
            ),
        ),
        (
            "GetOriginRequestPolicyConfig",
            deferred(
                "Config is already nested in ListOriginRequestPolicies; config-only result lacks policy ID and adds only ETag.",
            ),
        ),
        (
            "GetRealtimeLogConfig",
            deferred(
                "ListRealtimeLogConfigs already returns ARN, Name, SamplingRate, EndPoints and Fields. This POST lookup adds no configuration and must not be confused with fetching log contents.",
            ),
        ),
        (
            "GetResourcePolicy",
            deferred(
                "Requires ResourceArn of an owned shared resource. Complete inventory needs a union of eligible owned-resource parents and ownership filtering; current bind selects one operation and cannot express that union.",
            ),
        ),
        (
            "GetResponseHeadersPolicy",
            deferred(
                "Custom ResponseHeadersPolicyConfig is already returned by ListResponseHeadersPolicies; Get adds only ETag. Managed policies remain reference data.",
            ),
        ),
        (
            "GetResponseHeadersPolicyConfig",
            deferred(
                "Config is already nested in ListResponseHeadersPolicies; config-only result lacks policy ID and adds only ETag.",
            ),
        ),
        (
            "GetStreamingDistributionConfig",
            deferred(
                "GetStreamingDistribution already returns StreamingDistributionConfig and an ARN-bound identity; config-only result adds no configuration and lacks its distribution ID.",
            ),
        ),
        (
            "ListConnectionFunctions",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("ConnectionFunctions")?),
                fixed: [
                    (path("MaxItems")?, FixedValue::Integer(100)),
                    (path("Stage")?, FixedValue::String("DEVELOPMENT".to_owned())),
                ]
                .into_iter()
                .collect(),
                identity: Some(Identity::Key(vec![path("Id")?])),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                paginator: Some(Paginator::Token(TokenPair {
                    input: path("Marker")?,
                    output: path("NextMarker")?,
                    optional: false,
                })),
                ..empty()
            },
        ),
        (
            "ListDistributionTenantsByCustomization",
            deferred(
                "Filtered WebACLArn or CertificateArn lookup returns the same DistributionTenantSummary records as unfiltered ListDistributionTenants; no additional inventory is produced.",
            ),
        ),
        (
            "ListDistributionsByCachePolicyId",
            deferred(
                "Returns scalar DistributionIdList.Items, not full distributions. Generic scalar-item identity plus a relation to the bound CachePolicyId is needed; overlay identity paths cannot name the scalar item itself.",
            ),
        ),
        (
            "ListDistributionsByKeyGroup",
            deferred(
                "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound KeyGroupId rather than treating IDs as independent configuration.",
            ),
        ),
        (
            "ListDistributionsByOriginRequestPolicyId",
            deferred(
                "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound OriginRequestPolicyId. No origin-header secret is returned by this ID-only operation.",
            ),
        ),
        (
            "ListDistributionsByOwnedResource",
            deferred(
                "DistributionIdOwnerList returns Id and OwnerAccountId for a ResourceArn, including cross-account consumers. Need eligible owned-resource parent union and cross-account relation targeting; one parent binding would silently narrow coverage.",
            ),
        ),
        (
            "ListDistributionsByResponseHeadersPolicyId",
            deferred(
                "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound ResponseHeadersPolicyId.",
            ),
        ),
        (
            "ListDistributionsByVpcOriginId",
            deferred(
                "Returns scalar DistributionIdList.Items; requires scalar-item identity and a relation retaining bound VpcOriginId, including resource-sharing account semantics.",
            ),
        ),
        (
            "ListInvalidations",
            deferred(
                "Requires DistributionId from currently secret-denied ListDistributions. Summary items contain Id, Status and CreateTime but omit parent distribution identity.",
            ),
        ),
    ])
}
