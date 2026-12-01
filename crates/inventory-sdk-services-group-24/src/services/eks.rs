use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "eks/op_describe_access_entry.rs"]
mod op_describe_access_entry;
#[path = "eks/op_describe_addon.rs"]
mod op_describe_addon;
#[path = "eks/op_describe_cluster.rs"]
mod op_describe_cluster;
#[path = "eks/op_describe_eks_anywhere_subscription.rs"]
mod op_describe_eks_anywhere_subscription;
#[path = "eks/op_describe_fargate_profile.rs"]
mod op_describe_fargate_profile;
#[path = "eks/op_describe_identity_provider_config.rs"]
mod op_describe_identity_provider_config;
#[path = "eks/op_describe_nodegroup.rs"]
mod op_describe_nodegroup;
#[path = "eks/op_describe_pod_identity_association.rs"]
mod op_describe_pod_identity_association;
#[path = "eks/op_list_access_entries.rs"]
mod op_list_access_entries;
#[path = "eks/op_list_addons.rs"]
mod op_list_addons;
#[path = "eks/op_list_associated_access_policies.rs"]
mod op_list_associated_access_policies;
#[path = "eks/op_list_capabilities.rs"]
mod op_list_capabilities;
#[path = "eks/op_list_certificate_authorities.rs"]
mod op_list_certificate_authorities;
#[path = "eks/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "eks/op_list_eks_anywhere_subscriptions.rs"]
mod op_list_eks_anywhere_subscriptions;
#[path = "eks/op_list_fargate_profiles.rs"]
mod op_list_fargate_profiles;
#[path = "eks/op_list_identity_provider_configs.rs"]
mod op_list_identity_provider_configs;
#[path = "eks/op_list_nodegroups.rs"]
mod op_list_nodegroups;
#[path = "eks/op_list_pod_identity_associations.rs"]
mod op_list_pod_identity_associations;

fn client(context: &Context) -> Result<aws_sdk_eks::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_eks::Client>("aws_sdk_eks", context.max_body_bytes(), || {
        let config = aws_sdk_eks::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_eks::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeAccessEntry" | "describe_access_entry" => true,
        "DescribeAddon" | "describe_addon" => true,
        "DescribeCluster" | "describe_cluster" => true,
        "DescribeEksAnywhereSubscription" | "describe_eks_anywhere_subscription" => true,
        "DescribeFargateProfile" | "describe_fargate_profile" => true,
        "DescribeIdentityProviderConfig" | "describe_identity_provider_config" => true,
        "DescribeNodegroup" | "describe_nodegroup" => true,
        "DescribePodIdentityAssociation" | "describe_pod_identity_association" => true,
        "ListAccessEntries" | "list_access_entries" => true,
        "ListAddons" | "list_addons" => true,
        "ListAssociatedAccessPolicies" | "list_associated_access_policies" => true,
        "ListCapabilities" | "list_capabilities" => true,
        "ListCertificateAuthorities" | "list_certificate_authorities" => true,
        "ListClusters" | "list_clusters" => true,
        "ListEksAnywhereSubscriptions" | "list_eks_anywhere_subscriptions" => true,
        "ListFargateProfiles" | "list_fargate_profiles" => true,
        "ListIdentityProviderConfigs" | "list_identity_provider_configs" => true,
        "ListNodegroups" | "list_nodegroups" => true,
        "ListPodIdentityAssociations" | "list_pod_identity_associations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccessEntry" | "describe_access_entry" => op_describe_access_entry::invoke(context, input).await,
        "DescribeAddon" | "describe_addon" => op_describe_addon::invoke(context, input).await,
        "DescribeCluster" | "describe_cluster" => op_describe_cluster::invoke(context, input).await,
        "DescribeEksAnywhereSubscription" | "describe_eks_anywhere_subscription" => op_describe_eks_anywhere_subscription::invoke(context, input).await,
        "DescribeFargateProfile" | "describe_fargate_profile" => op_describe_fargate_profile::invoke(context, input).await,
        "DescribeIdentityProviderConfig" | "describe_identity_provider_config" => op_describe_identity_provider_config::invoke(context, input).await,
        "DescribeNodegroup" | "describe_nodegroup" => op_describe_nodegroup::invoke(context, input).await,
        "DescribePodIdentityAssociation" | "describe_pod_identity_association" => op_describe_pod_identity_association::invoke(context, input).await,
        "ListAccessEntries" | "list_access_entries" => op_list_access_entries::invoke(context, input).await,
        "ListAddons" | "list_addons" => op_list_addons::invoke(context, input).await,
        "ListAssociatedAccessPolicies" | "list_associated_access_policies" => op_list_associated_access_policies::invoke(context, input).await,
        "ListCapabilities" | "list_capabilities" => op_list_capabilities::invoke(context, input).await,
        "ListCertificateAuthorities" | "list_certificate_authorities" => op_list_certificate_authorities::invoke(context, input).await,
        "ListClusters" | "list_clusters" => op_list_clusters::invoke(context, input).await,
        "ListEksAnywhereSubscriptions" | "list_eks_anywhere_subscriptions" => op_list_eks_anywhere_subscriptions::invoke(context, input).await,
        "ListFargateProfiles" | "list_fargate_profiles" => op_list_fargate_profiles::invoke(context, input).await,
        "ListIdentityProviderConfigs" | "list_identity_provider_configs" => op_list_identity_provider_configs::invoke(context, input).await,
        "ListNodegroups" | "list_nodegroups" => op_list_nodegroups::invoke(context, input).await,
        "ListPodIdentityAssociations" | "list_pod_identity_associations" => op_list_pod_identity_associations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eks"))),
    }
}
