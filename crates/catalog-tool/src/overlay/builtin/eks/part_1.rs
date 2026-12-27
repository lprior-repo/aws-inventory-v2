use super::super::lowering::{arn, from_binding, operations, plan};
use super::super::{name, path};
use crate::overlay::{Binding, ContextSource, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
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
    })
}
