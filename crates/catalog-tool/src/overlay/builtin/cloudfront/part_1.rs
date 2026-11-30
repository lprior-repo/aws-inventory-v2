use super::super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, FixedValue, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass,
    Paginator, Scope, TokenPair,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetTrustStore",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("TrustStore")?),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                bind: [(
                    path("Identifier")?,
                    Binding::From {
                        operation: name("ListTrustStores")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "ListVpcOrigins",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("VpcOriginList.Items")?),
                fixed: [(path("MaxItems")?, FixedValue::Integer(100))]
                    .into_iter()
                    .collect(),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(Paginator::Tokens {
                    pairs: vec![TokenPair {
                        input: path("Marker")?,
                        output: path("VpcOriginList.NextMarker")?,
                        optional: false,
                    }],
                    truncated: Some(path("VpcOriginList.IsTruncated")?),
                }),
                ..empty()
            },
        ),
        (
            "GetVpcOrigin",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("VpcOrigin")?),
                exclude_from_hash: vec![path("LastModifiedTime")?],
                bind: [(
                    path("Id")?,
                    Binding::From {
                        operation: name("ListVpcOrigins")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::Arn(path("Arn")?)),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "GetDistribution",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("Distribution")?),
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
                bind: [(
                    path("Id")?,
                    Binding::From {
                        operation: name("ListDistributions")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                identity: Some(Identity::Arn(path("ARN")?)),
                paginator: Some(Paginator::None),
                ..empty()
            },
        ),
        (
            "GetDistributionConfig",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Secret)),
                ..empty()
            },
        ),
        (
            "ListDistributions",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("DistributionList.Items")?),
                identity: Some(Identity::Arn(path("ARN")?)),
                exclude_response_members: vec![
                    path("DistributionList.Items.Origins.Items.CustomHeaders.Items.HeaderValue")?,
                    path("DistributionList.Items.Comment")?,
                ],
                paginator: Some(Paginator::Token(TokenPair {
                    input: path("Marker")?,
                    output: path("DistributionList.NextMarker")?,
                    optional: false,
                })),
                ..empty()
            },
        ),
        (
            "ListDistributionsByAnycastIpListId",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("DistributionList.Items")?),
                identity: Some(Identity::Arn(path("ARN")?)),
                exclude_response_members: vec![
                    path("DistributionList.Items.Origins.Items.CustomHeaders.Items.HeaderValue")?,
                    path("DistributionList.Items.Comment")?,
                ],
                bind: [(
                    path("AnycastIpListId")?,
                    Binding::From {
                        operation: name("ListAnycastIpLists")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                paginator: Some(Paginator::Token(TokenPair {
                    input: path("Marker")?,
                    output: path("DistributionList.NextMarker")?,
                    optional: false,
                })),
                ..empty()
            },
        ),
        (
            "ListDistributionsByConnectionFunction",
            OperationOverlay {
                class: Some(OverlayClass::Defer),
                defer_reason: Some("ConnectionFunctionIdentifier needs the ListConnectionFunctions parent, which is deferred. The filtered set is a subset of ListDistributions, which already enumerates every distribution with exclusions.".to_owned()),
                ..empty()
            },
        ),
        (
            "ListDistributionsByConnectionMode",
            OperationOverlay {
                class: Some(OverlayClass::Defer),
                defer_reason: Some("ConnectionMode is an enum (direct, tenant-only) and a single fixed input cannot fan out both values. The filtered set is a subset of ListDistributions, which already enumerates every distribution with exclusions.".to_owned()),
                ..empty()
            },
        ),
        (
            "ListDistributionsByRealtimeLogConfig",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("DistributionList.Items")?),
                identity: Some(Identity::Arn(path("ARN")?)),
                exclude_response_members: vec![
                    path("DistributionList.Items.Origins.Items.CustomHeaders.Items.HeaderValue")?,
                    path("DistributionList.Items.Comment")?,
                ],
                bind: [(
                    path("RealtimeLogConfigArn")?,
                    Binding::From {
                        operation: name("ListRealtimeLogConfigs")?,
                        path: path("ARN")?,
                    },
                )]
                .into_iter()
                .collect(),
                paginator: Some(Paginator::Token(TokenPair {
                    input: path("Marker")?,
                    output: path("DistributionList.NextMarker")?,
                    optional: false,
                })),
                ..empty()
            },
        ),
        (
            "ListDistributionsByTrustStore",
            OperationOverlay {
                class: Some(OverlayClass::Enumerate),
                scope: Some(Scope::Account),
                items: Some(ItemSelector::parse("DistributionList.Items")?),
                identity: Some(Identity::Arn(path("ARN")?)),
                exclude_response_members: vec![
                    path("DistributionList.Items.Origins.Items.CustomHeaders.Items.HeaderValue")?,
                    path("DistributionList.Items.Comment")?,
                ],
                bind: [(
                    path("TrustStoreIdentifier")?,
                    Binding::From {
                        operation: name("ListTrustStores")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                paginator: Some(Paginator::Token(TokenPair {
                    input: path("Marker")?,
                    output: path("DistributionList.NextMarker")?,
                    optional: false,
                })),
                ..empty()
            },
        ),
        (
            "ListDistributionsByWebACLId",
            OperationOverlay {
                class: Some(OverlayClass::Defer),
                defer_reason: Some("WebACLId is a WAF web ACL identifier with no modeled parent list in this catalog. The filtered set is a subset of ListDistributions, which already enumerates every distribution with exclusions.".to_owned()),
                ..empty()
            },
        ),
        (
            "GetPublicKey",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Secret)),
                ..empty()
            },
        ),
        (
            "GetPublicKeyConfig",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Secret)),
                ..empty()
            },
        ),
        (
            "ListPublicKeys",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Secret)),
                ..empty()
            },
        ),
        (
            "GetFunction",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Content)),
                ..empty()
            },
        ),
        (
            "GetConnectionFunction",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Content)),
                ..empty()
            },
        ),
        (
            "GetManagedCertificateDetails",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::Secret)),
                ..empty()
            },
        ),
        (
            "ListConflictingAliases",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
                ..empty()
            },
        ),
        (
            "ListDomainConflicts",
            OperationOverlay {
                class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
                ..empty()
            },
        ),
    ])
}
