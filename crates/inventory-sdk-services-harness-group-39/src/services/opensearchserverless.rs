use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "opensearchserverless/op_create_access_policy.rs"]
mod op_create_access_policy;
#[path = "opensearchserverless/op_create_collection.rs"]
mod op_create_collection;
#[path = "opensearchserverless/op_create_collection_group.rs"]
mod op_create_collection_group;
#[path = "opensearchserverless/op_create_lifecycle_policy.rs"]
mod op_create_lifecycle_policy;
#[path = "opensearchserverless/op_create_security_config.rs"]
mod op_create_security_config;
#[path = "opensearchserverless/op_create_security_policy.rs"]
mod op_create_security_policy;
#[path = "opensearchserverless/op_create_vpc_endpoint.rs"]
mod op_create_vpc_endpoint;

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
        "CreateAccessPolicy" | "create_access_policy" => true,
        "CreateCollection" | "create_collection" => true,
        "CreateCollectionGroup" | "create_collection_group" => true,
        "CreateLifecyclePolicy" | "create_lifecycle_policy" => true,
        "CreateSecurityConfig" | "create_security_config" => true,
        "CreateSecurityPolicy" | "create_security_policy" => true,
        "CreateVpcEndpoint" | "create_vpc_endpoint" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAccessPolicy" | "create_access_policy" => op_create_access_policy::invoke(context, input).await,
        "CreateCollection" | "create_collection" => op_create_collection::invoke(context, input).await,
        "CreateCollectionGroup" | "create_collection_group" => op_create_collection_group::invoke(context, input).await,
        "CreateLifecyclePolicy" | "create_lifecycle_policy" => op_create_lifecycle_policy::invoke(context, input).await,
        "CreateSecurityConfig" | "create_security_config" => op_create_security_config::invoke(context, input).await,
        "CreateSecurityPolicy" | "create_security_policy" => op_create_security_policy::invoke(context, input).await,
        "CreateVpcEndpoint" | "create_vpc_endpoint" => op_create_vpc_endpoint::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "opensearchserverless"))),
    }
}
