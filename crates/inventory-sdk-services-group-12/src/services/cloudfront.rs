use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudfront/op_get_anycast_ip_list.rs"]
mod op_get_anycast_ip_list;
#[path = "cloudfront/op_get_connection_group.rs"]
mod op_get_connection_group;
#[path = "cloudfront/op_get_distribution.rs"]
mod op_get_distribution;
#[path = "cloudfront/op_get_streaming_distribution.rs"]
mod op_get_streaming_distribution;
#[path = "cloudfront/op_get_trust_store.rs"]
mod op_get_trust_store;
#[path = "cloudfront/op_get_vpc_origin.rs"]
mod op_get_vpc_origin;
#[path = "cloudfront/op_list_anycast_ip_lists.rs"]
mod op_list_anycast_ip_lists;
#[path = "cloudfront/op_list_cache_policies.rs"]
mod op_list_cache_policies;
#[path = "cloudfront/op_list_cloud_front_origin_access_identities.rs"]
mod op_list_cloud_front_origin_access_identities;
#[path = "cloudfront/op_list_connection_functions.rs"]
mod op_list_connection_functions;
#[path = "cloudfront/op_list_connection_groups.rs"]
mod op_list_connection_groups;
#[path = "cloudfront/op_list_continuous_deployment_policies.rs"]
mod op_list_continuous_deployment_policies;
#[path = "cloudfront/op_list_distribution_tenants.rs"]
mod op_list_distribution_tenants;
#[path = "cloudfront/op_list_distributions.rs"]
mod op_list_distributions;
#[path = "cloudfront/op_list_field_level_encryption_configs.rs"]
mod op_list_field_level_encryption_configs;
#[path = "cloudfront/op_list_field_level_encryption_profiles.rs"]
mod op_list_field_level_encryption_profiles;
#[path = "cloudfront/op_list_functions.rs"]
mod op_list_functions;
#[path = "cloudfront/op_list_key_groups.rs"]
mod op_list_key_groups;
#[path = "cloudfront/op_list_key_value_stores.rs"]
mod op_list_key_value_stores;
#[path = "cloudfront/op_list_origin_access_controls.rs"]
mod op_list_origin_access_controls;
#[path = "cloudfront/op_list_origin_request_policies.rs"]
mod op_list_origin_request_policies;
#[path = "cloudfront/op_list_realtime_log_configs.rs"]
mod op_list_realtime_log_configs;
#[path = "cloudfront/op_list_response_headers_policies.rs"]
mod op_list_response_headers_policies;
#[path = "cloudfront/op_list_streaming_distributions.rs"]
mod op_list_streaming_distributions;
#[path = "cloudfront/op_list_trust_stores.rs"]
mod op_list_trust_stores;
#[path = "cloudfront/op_list_vpc_origins.rs"]
mod op_list_vpc_origins;

fn client(context: &Context) -> Result<aws_sdk_cloudfront::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudfront::Client>("aws_sdk_cloudfront", context.max_body_bytes(), || {
        let config = aws_sdk_cloudfront::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudfront::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetAnycastIpList" | "get_anycast_ip_list" | "GetConnectionGroup" | "get_connection_group" | "GetDistribution" | "get_distribution" | "GetStreamingDistribution" | "get_streaming_distribution" | "GetTrustStore" | "get_trust_store" | "GetVpcOrigin" | "get_vpc_origin" | "ListAnycastIpLists" | "list_anycast_ip_lists" | "ListCachePolicies" | "list_cache_policies" | "ListCloudFrontOriginAccessIdentities" | "list_cloud_front_origin_access_identities" | "ListConnectionFunctions" | "list_connection_functions" | "ListConnectionGroups" | "list_connection_groups" | "ListContinuousDeploymentPolicies" | "list_continuous_deployment_policies" | "ListDistributionTenants" | "list_distribution_tenants" | "ListDistributions" | "list_distributions" | "ListFieldLevelEncryptionConfigs" | "list_field_level_encryption_configs" | "ListFieldLevelEncryptionProfiles" | "list_field_level_encryption_profiles" | "ListFunctions" | "list_functions" | "ListKeyGroups" | "list_key_groups" | "ListKeyValueStores" | "list_key_value_stores" | "ListOriginAccessControls" | "list_origin_access_controls" | "ListOriginRequestPolicies" | "list_origin_request_policies" | "ListRealtimeLogConfigs" | "list_realtime_log_configs" | "ListResponseHeadersPolicies" | "list_response_headers_policies" | "ListStreamingDistributions" | "list_streaming_distributions" | "ListTrustStores" | "list_trust_stores" | "ListVpcOrigins" | "list_vpc_origins")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAnycastIpList" | "get_anycast_ip_list" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_anycast_ip_list::invoke(context, input)); future.await }
        "GetConnectionGroup" | "get_connection_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_connection_group::invoke(context, input)); future.await }
        "GetDistribution" | "get_distribution" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_distribution::invoke(context, input)); future.await }
        "GetStreamingDistribution" | "get_streaming_distribution" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_streaming_distribution::invoke(context, input)); future.await }
        "GetTrustStore" | "get_trust_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_trust_store::invoke(context, input)); future.await }
        "GetVpcOrigin" | "get_vpc_origin" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_vpc_origin::invoke(context, input)); future.await }
        "ListAnycastIpLists" | "list_anycast_ip_lists" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_anycast_ip_lists::invoke(context, input)); future.await }
        "ListCachePolicies" | "list_cache_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cache_policies::invoke(context, input)); future.await }
        "ListCloudFrontOriginAccessIdentities" | "list_cloud_front_origin_access_identities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cloud_front_origin_access_identities::invoke(context, input)); future.await }
        "ListConnectionFunctions" | "list_connection_functions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connection_functions::invoke(context, input)); future.await }
        "ListConnectionGroups" | "list_connection_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connection_groups::invoke(context, input)); future.await }
        "ListContinuousDeploymentPolicies" | "list_continuous_deployment_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_continuous_deployment_policies::invoke(context, input)); future.await }
        "ListDistributionTenants" | "list_distribution_tenants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_distribution_tenants::invoke(context, input)); future.await }
        "ListDistributions" | "list_distributions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_distributions::invoke(context, input)); future.await }
        "ListFieldLevelEncryptionConfigs" | "list_field_level_encryption_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_field_level_encryption_configs::invoke(context, input)); future.await }
        "ListFieldLevelEncryptionProfiles" | "list_field_level_encryption_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_field_level_encryption_profiles::invoke(context, input)); future.await }
        "ListFunctions" | "list_functions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_functions::invoke(context, input)); future.await }
        "ListKeyGroups" | "list_key_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_key_groups::invoke(context, input)); future.await }
        "ListKeyValueStores" | "list_key_value_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_key_value_stores::invoke(context, input)); future.await }
        "ListOriginAccessControls" | "list_origin_access_controls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_origin_access_controls::invoke(context, input)); future.await }
        "ListOriginRequestPolicies" | "list_origin_request_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_origin_request_policies::invoke(context, input)); future.await }
        "ListRealtimeLogConfigs" | "list_realtime_log_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_realtime_log_configs::invoke(context, input)); future.await }
        "ListResponseHeadersPolicies" | "list_response_headers_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_response_headers_policies::invoke(context, input)); future.await }
        "ListStreamingDistributions" | "list_streaming_distributions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_streaming_distributions::invoke(context, input)); future.await }
        "ListTrustStores" | "list_trust_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trust_stores::invoke(context, input)); future.await }
        "ListVpcOrigins" | "list_vpc_origins" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpc_origins::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudfront"))),
    }
}
