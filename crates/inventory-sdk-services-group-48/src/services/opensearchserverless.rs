use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListAccessPolicies" | "list_access_policies" | "ListCollectionGroups" | "list_collection_groups" | "ListCollections" | "list_collections" | "ListLifecyclePolicies" | "list_lifecycle_policies" | "ListSecurityConfigs" | "list_security_configs" | "ListSecurityPolicies" | "list_security_policies" | "ListVpcEndpoints" | "list_vpc_endpoints")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessPolicies" | "list_access_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_access_policies::invoke(context, input)); future.await }
        "ListCollectionGroups" | "list_collection_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_collection_groups::invoke(context, input)); future.await }
        "ListCollections" | "list_collections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_collections::invoke(context, input)); future.await }
        "ListLifecyclePolicies" | "list_lifecycle_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_lifecycle_policies::invoke(context, input)); future.await }
        "ListSecurityConfigs" | "list_security_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_security_configs::invoke(context, input)); future.await }
        "ListSecurityPolicies" | "list_security_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_security_policies::invoke(context, input)); future.await }
        "ListVpcEndpoints" | "list_vpc_endpoints" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpc_endpoints::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "opensearchserverless"))),
    }
}
