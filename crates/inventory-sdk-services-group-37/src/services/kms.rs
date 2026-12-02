use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "kms/op_describe_custom_key_stores.rs"]
mod op_describe_custom_key_stores;
#[path = "kms/op_list_aliases.rs"]
mod op_list_aliases;
#[path = "kms/op_list_grants.rs"]
mod op_list_grants;
#[path = "kms/op_list_key_policies.rs"]
mod op_list_key_policies;
#[path = "kms/op_list_keys.rs"]
mod op_list_keys;

fn client(context: &Context) -> Result<aws_sdk_kms::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_kms::Client>("aws_sdk_kms", context.max_body_bytes(), || {
        let config = aws_sdk_kms::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_kms::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeCustomKeyStores" | "describe_custom_key_stores" | "ListAliases" | "list_aliases" | "ListGrants" | "list_grants" | "ListKeyPolicies" | "list_key_policies" | "ListKeys" | "list_keys")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeCustomKeyStores" | "describe_custom_key_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_custom_key_stores::invoke(context, input)); future.await }
        "ListAliases" | "list_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aliases::invoke(context, input)); future.await }
        "ListGrants" | "list_grants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_grants::invoke(context, input)); future.await }
        "ListKeyPolicies" | "list_key_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_key_policies::invoke(context, input)); future.await }
        "ListKeys" | "list_keys" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_keys::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "kms"))),
    }
}
