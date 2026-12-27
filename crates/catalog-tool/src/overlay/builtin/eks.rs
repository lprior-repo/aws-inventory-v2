use super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::{name, path};
use crate::overlay::{Binding, ContextSource, FixedValue, Identity, IdentityField, Paginator};

super::lowering::reviewed_service! {
    "eks", "2026-11-15", "Automated Sol model review";
    plans operations! {
        "DescribeAccessEntry" => plan!(Expand Region "accessEntry", arn("accessEntryArn")?, Paginator::None,
            bind: [(path("clusterName")?, Binding::Context { operation: name("ListAccessEntries")?, source: ContextSource::Request, path: path("clusterName")? }), (path("principalArn")?, Binding::From { operation: name("ListAccessEntries")?, path: path("$")? })].into_iter().collect()),
        "DescribeAddon" => plan!(Expand Region "addon", arn("addonArn")?, Paginator::None,
            bind: [(path("clusterName")?, Binding::Context { operation: name("ListAddons")?, source: ContextSource::Request, path: path("clusterName")? }), (path("addonName")?, Binding::From { operation: name("ListAddons")?, path: path("$")? })].into_iter().collect(),
            exclude_response_members: vec![path("addon.configurationValues")?]),
        "DescribeCluster" => plan!(Enumerate Region "cluster", arn("arn")?, Paginator::None,
            exclude_response_members: vec![path("cluster.connectorConfig.activationCode")?],
            bind: from_binding("name", "ListClusters", "$")?),
        "DescribeEksAnywhereSubscription" => plan!(Expand Region "subscription", arn("arn")?, Paginator::None,
            bind: from_binding("id", "ListEksAnywhereSubscriptions", "id")?,
            queryable: vec![path("id")?],
            exclude_response_members: vec![path("subscription.licenses.token")?]),
        "DescribeFargateProfile" => plan!(Expand Region "fargateProfile", arn("fargateProfileArn")?, Paginator::None,
            bind: [(path("clusterName")?, Binding::Context { operation: name("ListFargateProfiles")?, source: ContextSource::Request, path: path("clusterName")? }), (path("fargateProfileName")?, Binding::From { operation: name("ListFargateProfiles")?, path: path("$")? })].into_iter().collect()),
        "DescribeIdentityProviderConfig" => plan!(
            Expand Region "identityProviderConfig", arn("oidc.identityProviderConfigArn")?, Paginator::None,
            bind: [(path("clusterName")?, Binding::Context { operation: name("ListIdentityProviderConfigs")?, source: ContextSource::Request, path: path("clusterName")? }), (path("identityProviderConfig.type")?, Binding::From { operation: name("ListIdentityProviderConfigs")?, path: path("type")? }), (path("identityProviderConfig.name")?, Binding::From { operation: name("ListIdentityProviderConfigs")?, path: path("name")? })].into_iter().collect()),
        "DescribeNodegroup" => plan!(Expand Region "nodegroup", arn("nodegroupArn")?, Paginator::None,
            bind: [(path("clusterName")?, Binding::Context { operation: name("ListNodegroups")?, source: ContextSource::Request, path: path("clusterName")? }), (path("nodegroupName")?, Binding::From { operation: name("ListNodegroups")?, path: path("$")? })].into_iter().collect()),
        "DescribePodIdentityAssociation" => plan!(Expand Region "association", arn("associationArn")?, Paginator::None,
            tags: Some(path("tags")?),
            bind: [(path("clusterName")?, Binding::From { operation: name("ListPodIdentityAssociations")?, path: path("clusterName")? }), (path("associationId")?, Binding::From { operation: name("ListPodIdentityAssociations")?, path: path("associationId")? })].into_iter().collect()),
        "ListAccessEntries" => plan!(
            Enumerate Region "accessEntries", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListAddons" => plan!(Enumerate Region "addons", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListAssociatedAccessPolicies" => plan!(
            Expand Region "associatedAccessPolicies", Identity::CorrelatedKey(vec![IdentityField::Request(path("clusterName")?), IdentityField::Request(path("principalArn")?), IdentityField::Selected(path("policyArn")?)]), cursor("nextToken", "nextToken")?,
            bind: [(path("clusterName")?, Binding::Context { operation: name("ListAccessEntries")?, source: ContextSource::Request, path: path("clusterName")? }), (path("principalArn")?, Binding::From { operation: name("ListAccessEntries")?, path: path("$")? })].into_iter().collect()),
        "ListCapabilities" => plan!(Expand Region "capabilities", arn("arn")?, cursor("nextToken", "nextToken")?,
            page_size: Some(5),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListCertificateAuthorities" => plan!(
            Expand Region "certificateAuthorities", Identity::CorrelatedKey(vec![IdentityField::Request(path("clusterName")?), IdentityField::Selected(path("id")?)]), cursor("nextToken", "nextToken")?,
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListClusters" => plan!(
            Enumerate Region "clusters", Identity::Template("arn:{partition}:eks:{region}:{account}:cluster/{$}".to_owned()), cursor("nextToken", "nextToken")?,
            page_size: Some(5),
            fixed: [(path("include")?, FixedValue::Strings(vec!["all".to_owned()]))].into_iter().collect()),
        "ListEksAnywhereSubscriptions" => plan!(
            Enumerate Region "subscriptions", arn("arn")?, cursor("nextToken", "nextToken")?,
            exclude_response_members: vec![path("subscriptions.licenses.token")?]),
        "ListFargateProfiles" => plan!(
            Enumerate Region "fargateProfileNames", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListIdentityProviderConfigs" => plan!(
            Enumerate Region "identityProviderConfigs", keys(&["type", "name"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListNodegroups" => plan!(
            Enumerate Region "nodegroups", keys(&["$"])?, cursor("nextToken", "nextToken")?,
            page_size: Some(100),
            bind: from_binding("clusterName", "ListClusters", "$")?),
        "ListPodIdentityAssociations" => plan!(
            Expand Region "associations", arn("associationArn")?, cursor("nextToken", "nextToken")?,
            page_size: Some(5),
            bind: from_binding("clusterName", "ListClusters", "$")?),
    }?;
    deny {
        Mutating => [
            ActivateCertificateAuthority, AssociateAccessPolicy, AssociateEncryptionConfig,
            AssociateIdentityProviderConfig, CancelUpdate, CreateAccessEntry, CreateAddon,
            CreateCapability, CreateCertificateAuthority, CreateCluster,
            CreateEksAnywhereSubscription, CreateFargateProfile, CreateNodegroup,
            CreatePodIdentityAssociation, DeleteAccessEntry, DeleteAddon, DeleteCapability,
            DeleteCertificateAuthority, DeleteCluster, DeleteEksAnywhereSubscription,
            DeleteFargateProfile, DeleteNodegroup, DeletePodIdentityAssociation, DeregisterCluster,
            DisassociateAccessPolicy, DisassociateIdentityProviderConfig, RegisterCluster,
            StartInsightsRefresh, TagResource, UntagResource, UpdateAccessEntry, UpdateAddon,
            UpdateCapability, UpdateClusterConfig, UpdateClusterVersion,
            UpdateEksAnywhereSubscription, UpdateNodegroupConfig, UpdateNodegroupVersion,
            UpdatePodIdentityAssociation,
        ],
        ReferenceData => [
            DescribeAddonConfiguration, DescribeAddonVersions, DescribeClusterVersions,
            ListAccessPolicies,
        ],
    }
    defer {
        "DescribeCapability" => "GET managed capability configuration; output root $, identity capability.arn, no paginator. Required capabilityName comes from ListCapabilities.capabilities[].capabilityName, but that item lacks required clusterName. Need correlated originating cluster request context rather than independently joining capability names and cluster names. EKS Capability detail kind/relation mappings are absent.",
        "DescribeCertificateAuthority" => "The list summary contains the owned CA metadata needed for inventory; describing it additionally returns certificate data, which is content and excluded.",
        "DescribeInsight" => "GET cluster configuration/upgrade insight; output root $, no paginator. ListInsights.insights[].id supplies required id but not required clusterName. Insight has no ARN or clusterName, so insight.id needs a cluster-qualified identity from request provenance. Need correlated cluster context across ListInsights/DescribeInsight and an individually reviewed API-only insight kind.",
        "DescribeInsightsRefresh" => "GET latest refresh status only; does not initiate refresh. Output message/status/startedAt/endedAt has no ARN, clusterName, or stable item identity. Requires parent-cluster identity/enrichment from required clusterName request context; do not identify a refresh resource by status or timestamps. An enrichment-only plan with inherited request identity is not represented by the current overlay.",
        "DescribeUpdate" => "GET asynchronous resource update status/errors, not a mutation. Output root $, no paginator. Required name/updateId and optional nodegroupName/addonName/capabilityName must preserve the exact ListUpdates request context. update.id lacks resource context; request-qualified identity and correlated multi-variant parent context are unavailable. Cluster-only collection would silently omit child-resource update histories.",
        "ListInsights" => "Read-only modeled POST /clusters/{clusterName}/insights lists configuration/upgrade findings in insights[]; default filter covers every category/status. Token nextToken -> nextToken, maxResults (1..100). Required clusterName can bind from ListClusters scalar item $; selected id lacks owning cluster context. Need cluster-qualified identity/correlated DescribeInsight expansion and a reviewed API-only kind. No StartInsightsRefresh call is authorized.",
        "ListTagsForResource" => "GET resource tags; required resourceArn, output root has only tags map, no response ARN or stable per-resource identity, no paginator. Tags are inline on modeled resource descriptions, so do not create standalone tag-value identities. Need explicit multi-resource ARN source selection and request-context enrichment/deduplication; current overlay represents neither a polymorphic tag enrichment nor inherited identity.",
        "ListUpdates" => "GET update IDs in updateIds[], token nextToken -> nextToken, maxResults (1..100). Required name and optional nodegroupName/addonName/capabilityName select distinct resource histories. Scalar ID can be selected with $, but selected items omit all resource context. Need request-qualified identity and correlated multi-variant parent request provenance; a single cluster-only plan would omit node-group/add-on/capability histories.",
    }
}
