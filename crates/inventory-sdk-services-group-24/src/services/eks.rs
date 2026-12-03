use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_access_entry;
mod op_describe_addon;
mod op_describe_cluster;
mod op_describe_eks_anywhere_subscription;
mod op_describe_fargate_profile;
mod op_describe_identity_provider_config;
mod op_describe_nodegroup;
mod op_describe_pod_identity_association;
mod op_list_access_entries;
mod op_list_addons;
mod op_list_associated_access_policies;
mod op_list_capabilities;
mod op_list_certificate_authorities;
mod op_list_clusters;
mod op_list_eks_anywhere_subscriptions;
mod op_list_fargate_profiles;
mod op_list_identity_provider_configs;
mod op_list_nodegroups;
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
