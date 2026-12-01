use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetAnycastIpList" | "get_anycast_ip_list" => true,
        "GetConnectionGroup" | "get_connection_group" => true,
        "GetDistribution" | "get_distribution" => true,
        "GetStreamingDistribution" | "get_streaming_distribution" => true,
        "GetTrustStore" | "get_trust_store" => true,
        "GetVpcOrigin" | "get_vpc_origin" => true,
        "ListAnycastIpLists" | "list_anycast_ip_lists" => true,
        "ListCachePolicies" | "list_cache_policies" => true,
        "ListCloudFrontOriginAccessIdentities" | "list_cloud_front_origin_access_identities" => true,
        "ListConnectionFunctions" | "list_connection_functions" => true,
        "ListConnectionGroups" | "list_connection_groups" => true,
        "ListContinuousDeploymentPolicies" | "list_continuous_deployment_policies" => true,
        "ListDistributionTenants" | "list_distribution_tenants" => true,
        "ListDistributions" | "list_distributions" => true,
        "ListFieldLevelEncryptionConfigs" | "list_field_level_encryption_configs" => true,
        "ListFieldLevelEncryptionProfiles" | "list_field_level_encryption_profiles" => true,
        "ListFunctions" | "list_functions" => true,
        "ListKeyGroups" | "list_key_groups" => true,
        "ListKeyValueStores" | "list_key_value_stores" => true,
        "ListOriginAccessControls" | "list_origin_access_controls" => true,
        "ListOriginRequestPolicies" | "list_origin_request_policies" => true,
        "ListRealtimeLogConfigs" | "list_realtime_log_configs" => true,
        "ListResponseHeadersPolicies" | "list_response_headers_policies" => true,
        "ListStreamingDistributions" | "list_streaming_distributions" => true,
        "ListTrustStores" | "list_trust_stores" => true,
        "ListVpcOrigins" | "list_vpc_origins" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAnycastIpList" | "get_anycast_ip_list" => op_get_anycast_ip_list::invoke(context, input).await,
        "GetConnectionGroup" | "get_connection_group" => op_get_connection_group::invoke(context, input).await,
        "GetDistribution" | "get_distribution" => op_get_distribution::invoke(context, input).await,
        "GetStreamingDistribution" | "get_streaming_distribution" => op_get_streaming_distribution::invoke(context, input).await,
        "GetTrustStore" | "get_trust_store" => op_get_trust_store::invoke(context, input).await,
        "GetVpcOrigin" | "get_vpc_origin" => op_get_vpc_origin::invoke(context, input).await,
        "ListAnycastIpLists" | "list_anycast_ip_lists" => op_list_anycast_ip_lists::invoke(context, input).await,
        "ListCachePolicies" | "list_cache_policies" => op_list_cache_policies::invoke(context, input).await,
        "ListCloudFrontOriginAccessIdentities" | "list_cloud_front_origin_access_identities" => op_list_cloud_front_origin_access_identities::invoke(context, input).await,
        "ListConnectionFunctions" | "list_connection_functions" => op_list_connection_functions::invoke(context, input).await,
        "ListConnectionGroups" | "list_connection_groups" => op_list_connection_groups::invoke(context, input).await,
        "ListContinuousDeploymentPolicies" | "list_continuous_deployment_policies" => op_list_continuous_deployment_policies::invoke(context, input).await,
        "ListDistributionTenants" | "list_distribution_tenants" => op_list_distribution_tenants::invoke(context, input).await,
        "ListDistributions" | "list_distributions" => op_list_distributions::invoke(context, input).await,
        "ListFieldLevelEncryptionConfigs" | "list_field_level_encryption_configs" => op_list_field_level_encryption_configs::invoke(context, input).await,
        "ListFieldLevelEncryptionProfiles" | "list_field_level_encryption_profiles" => op_list_field_level_encryption_profiles::invoke(context, input).await,
        "ListFunctions" | "list_functions" => op_list_functions::invoke(context, input).await,
        "ListKeyGroups" | "list_key_groups" => op_list_key_groups::invoke(context, input).await,
        "ListKeyValueStores" | "list_key_value_stores" => op_list_key_value_stores::invoke(context, input).await,
        "ListOriginAccessControls" | "list_origin_access_controls" => op_list_origin_access_controls::invoke(context, input).await,
        "ListOriginRequestPolicies" | "list_origin_request_policies" => op_list_origin_request_policies::invoke(context, input).await,
        "ListRealtimeLogConfigs" | "list_realtime_log_configs" => op_list_realtime_log_configs::invoke(context, input).await,
        "ListResponseHeadersPolicies" | "list_response_headers_policies" => op_list_response_headers_policies::invoke(context, input).await,
        "ListStreamingDistributions" | "list_streaming_distributions" => op_list_streaming_distributions::invoke(context, input).await,
        "ListTrustStores" | "list_trust_stores" => op_list_trust_stores::invoke(context, input).await,
        "ListVpcOrigins" | "list_vpc_origins" => op_list_vpc_origins::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudfront"))),
    }
}
