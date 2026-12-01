use super::super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, ContextSource, Identity, ItemSelector, NameError, OperationOverlay, OverlayClass,
    Paginator, Scope,
};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
("DeleteFargateProfile", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("DeleteNodegroup", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("DeletePodIdentityAssociation", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("DeregisterCluster", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::Mutating)),
        ..empty()
    }),
("DescribeAccessEntry", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("accessEntry")?),
        bind: [(path("clusterName")?, Binding::Context { operation: name("ListAccessEntries")?, source: ContextSource::Request, path: path("clusterName")? }), (path("principalArn")?, Binding::From { operation: name("ListAccessEntries")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("accessEntryArn")?)),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeAddon", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("addon")?),
        bind: [(path("clusterName")?, Binding::Context { operation: name("ListAddons")?, source: ContextSource::Request, path: path("clusterName")? }), (path("addonName")?, Binding::From { operation: name("ListAddons")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("addonArn")?)),
        exclude_response_members: vec![path("addon.configurationValues")?],
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeAddonConfiguration", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DescribeAddonVersions", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DescribeCapability", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("GET managed capability configuration; output root $, identity capability.arn, no paginator. Required capabilityName comes from ListCapabilities.capabilities[].capabilityName, but that item lacks required clusterName. Need correlated originating cluster request context rather than independently joining capability names and cluster names. EKS Capability detail kind/relation mappings are absent.".to_owned()),
        ..empty()
    }),
("DescribeCertificateAuthority", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("The list summary contains the owned CA metadata needed for inventory; describing it additionally returns certificate data, which is content and excluded.".to_owned()),
        ..empty()
    }),
("DescribeCluster", OperationOverlay {
        class: Some(OverlayClass::Enumerate),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("cluster")?),
        identity: Some(Identity::Arn(path("arn")?)),
        exclude_response_members: vec![path("cluster.connectorConfig.activationCode")?],
        bind: [(path("name")?, Binding::From { operation: name("ListClusters")?, path: path("$")? })].into_iter().collect(),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeClusterVersions", OperationOverlay {
        class: Some(OverlayClass::Deny(DenyReason::ReferenceData)),
        ..empty()
    }),
("DescribeEksAnywhereSubscription", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("subscription")?),
        identity: Some(Identity::Arn(path("arn")?)),
        bind: [(path("id")?, Binding::From { operation: name("ListEksAnywhereSubscriptions")?, path: path("id")? })].into_iter().collect(),
        queryable: vec![path("id")?],
        exclude_response_members: vec![path("subscription.licenses.token")?],
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeFargateProfile", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("fargateProfile")?),
        bind: [(path("clusterName")?, Binding::Context { operation: name("ListFargateProfiles")?, source: ContextSource::Request, path: path("clusterName")? }), (path("fargateProfileName")?, Binding::From { operation: name("ListFargateProfiles")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("fargateProfileArn")?)),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeIdentityProviderConfig", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("identityProviderConfig")?),
        bind: [(path("clusterName")?, Binding::Context { operation: name("ListIdentityProviderConfigs")?, source: ContextSource::Request, path: path("clusterName")? }), (path("identityProviderConfig.type")?, Binding::From { operation: name("ListIdentityProviderConfigs")?, path: path("type")? }), (path("identityProviderConfig.name")?, Binding::From { operation: name("ListIdentityProviderConfigs")?, path: path("name")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("oidc.identityProviderConfigArn")?)),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeInsight", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("GET cluster configuration/upgrade insight; output root $, no paginator. ListInsights.insights[].id supplies required id but not required clusterName. Insight has no ARN or clusterName, so insight.id needs a cluster-qualified identity from request provenance. Need correlated cluster context across ListInsights/DescribeInsight and an individually reviewed API-only insight kind.".to_owned()),
        ..empty()
    }),
("DescribeInsightsRefresh", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("GET latest refresh status only; does not initiate refresh. Output message/status/startedAt/endedAt has no ARN, clusterName, or stable item identity. Requires parent-cluster identity/enrichment from required clusterName request context; do not identify a refresh resource by status or timestamps. An enrichment-only plan with inherited request identity is not represented by the current overlay.".to_owned()),
        ..empty()
    }),
("DescribeNodegroup", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("nodegroup")?),
        bind: [(path("clusterName")?, Binding::Context { operation: name("ListNodegroups")?, source: ContextSource::Request, path: path("clusterName")? }), (path("nodegroupName")?, Binding::From { operation: name("ListNodegroups")?, path: path("$")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("nodegroupArn")?)),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribePodIdentityAssociation", OperationOverlay {
        class: Some(OverlayClass::Expand),
        scope: Some(Scope::Region),
        items: Some(ItemSelector::parse("association")?),
        tags: Some(path("tags")?),
        bind: [(path("clusterName")?, Binding::From { operation: name("ListPodIdentityAssociations")?, path: path("clusterName")? }), (path("associationId")?, Binding::From { operation: name("ListPodIdentityAssociations")?, path: path("associationId")? })].into_iter().collect(),
        identity: Some(Identity::Arn(path("associationArn")?)),
        paginator: Some(Paginator::None),
        ..empty()
    }),
("DescribeUpdate", OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some("GET asynchronous resource update status/errors, not a mutation. Output root $, no paginator. Required name/updateId and optional nodegroupName/addonName/capabilityName must preserve the exact ListUpdates request context. update.id lacks resource context; request-qualified identity and correlated multi-variant parent context are unavailable. Cluster-only collection would silently omit child-resource update histories.".to_owned()),
        ..empty()
    })
    ])
}
