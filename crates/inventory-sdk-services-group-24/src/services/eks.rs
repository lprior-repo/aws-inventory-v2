use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "DescribeAccessEntry" | "describe_access_entry" | "DescribeAddon" | "describe_addon" | "DescribeCluster" | "describe_cluster" | "DescribeEksAnywhereSubscription" | "describe_eks_anywhere_subscription" | "DescribeFargateProfile" | "describe_fargate_profile" | "DescribeIdentityProviderConfig" | "describe_identity_provider_config" | "DescribeNodegroup" | "describe_nodegroup" | "DescribePodIdentityAssociation" | "describe_pod_identity_association" | "ListAccessEntries" | "list_access_entries" | "ListAddons" | "list_addons" | "ListAssociatedAccessPolicies" | "list_associated_access_policies" | "ListCapabilities" | "list_capabilities" | "ListCertificateAuthorities" | "list_certificate_authorities" | "ListClusters" | "list_clusters" | "ListEksAnywhereSubscriptions" | "list_eks_anywhere_subscriptions" | "ListFargateProfiles" | "list_fargate_profiles" | "ListIdentityProviderConfigs" | "list_identity_provider_configs" | "ListNodegroups" | "list_nodegroups" | "ListPodIdentityAssociations" | "list_pod_identity_associations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccessEntry" | "describe_access_entry" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_access_entry::invoke(context, input)); future.await }
        "DescribeAddon" | "describe_addon" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_addon::invoke(context, input)); future.await }
        "DescribeCluster" | "describe_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cluster::invoke(context, input)); future.await }
        "DescribeEksAnywhereSubscription" | "describe_eks_anywhere_subscription" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_eks_anywhere_subscription::invoke(context, input)); future.await }
        "DescribeFargateProfile" | "describe_fargate_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fargate_profile::invoke(context, input)); future.await }
        "DescribeIdentityProviderConfig" | "describe_identity_provider_config" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_identity_provider_config::invoke(context, input)); future.await }
        "DescribeNodegroup" | "describe_nodegroup" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_nodegroup::invoke(context, input)); future.await }
        "DescribePodIdentityAssociation" | "describe_pod_identity_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_pod_identity_association::invoke(context, input)); future.await }
        "ListAccessEntries" | "list_access_entries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_entries::invoke(context, input)); future.await }
        "ListAddons" | "list_addons" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_addons::invoke(context, input)); future.await }
        "ListAssociatedAccessPolicies" | "list_associated_access_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_associated_access_policies::invoke(context, input)); future.await }
        "ListCapabilities" | "list_capabilities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_capabilities::invoke(context, input)); future.await }
        "ListCertificateAuthorities" | "list_certificate_authorities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_certificate_authorities::invoke(context, input)); future.await }
        "ListClusters" | "list_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters::invoke(context, input)); future.await }
        "ListEksAnywhereSubscriptions" | "list_eks_anywhere_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_eks_anywhere_subscriptions::invoke(context, input)); future.await }
        "ListFargateProfiles" | "list_fargate_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_fargate_profiles::invoke(context, input)); future.await }
        "ListIdentityProviderConfigs" | "list_identity_provider_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_identity_provider_configs::invoke(context, input)); future.await }
        "ListNodegroups" | "list_nodegroups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_nodegroups::invoke(context, input)); future.await }
        "ListPodIdentityAssociations" | "list_pod_identity_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pod_identity_associations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eks"))),
    }
}
