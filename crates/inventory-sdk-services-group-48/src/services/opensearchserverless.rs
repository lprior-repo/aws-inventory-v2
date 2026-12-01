use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "opensearchserverless/op_list_access_policies.rs"]
mod op_list_access_policies;
#[path = "opensearchserverless/op_list_collection_groups.rs"]
mod op_list_collection_groups;
#[path = "opensearchserverless/op_list_collections.rs"]
mod op_list_collections;
#[path = "opensearchserverless/op_list_lifecycle_policies.rs"]
mod op_list_lifecycle_policies;
#[path = "opensearchserverless/op_list_security_configs.rs"]
mod op_list_security_configs;
#[path = "opensearchserverless/op_list_security_policies.rs"]
mod op_list_security_policies;
#[path = "opensearchserverless/op_list_vpc_endpoints.rs"]
mod op_list_vpc_endpoints;

fn client(context: &Context) -> Result<aws_sdk_opensearchserverless::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_opensearchserverless::Client>("aws_sdk_opensearchserverless", context.max_body_bytes(), || {
        let config = aws_sdk_opensearchserverless::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_opensearchserverless::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAccessPolicies" | "list_access_policies" => true,
        "ListCollectionGroups" | "list_collection_groups" => true,
        "ListCollections" | "list_collections" => true,
        "ListLifecyclePolicies" | "list_lifecycle_policies" => true,
        "ListSecurityConfigs" | "list_security_configs" => true,
        "ListSecurityPolicies" | "list_security_policies" => true,
        "ListVpcEndpoints" | "list_vpc_endpoints" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessPolicies" | "list_access_policies" => op_list_access_policies::invoke(context, input).await,
        "ListCollectionGroups" | "list_collection_groups" => op_list_collection_groups::invoke(context, input).await,
        "ListCollections" | "list_collections" => op_list_collections::invoke(context, input).await,
        "ListLifecyclePolicies" | "list_lifecycle_policies" => op_list_lifecycle_policies::invoke(context, input).await,
        "ListSecurityConfigs" | "list_security_configs" => op_list_security_configs::invoke(context, input).await,
        "ListSecurityPolicies" | "list_security_policies" => op_list_security_policies::invoke(context, input).await,
        "ListVpcEndpoints" | "list_vpc_endpoints" => op_list_vpc_endpoints::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "opensearchserverless"))),
    }
}
