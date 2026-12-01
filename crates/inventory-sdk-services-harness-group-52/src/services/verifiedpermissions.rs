use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "verifiedpermissions/op_create_identity_source.rs"]
mod op_create_identity_source;
#[path = "verifiedpermissions/op_create_policy.rs"]
mod op_create_policy;
#[path = "verifiedpermissions/op_create_policy_store.rs"]
mod op_create_policy_store;
#[path = "verifiedpermissions/op_create_policy_store_alias.rs"]
mod op_create_policy_store_alias;
#[path = "verifiedpermissions/op_create_policy_template.rs"]
mod op_create_policy_template;

fn client(context: &Context) -> Result<aws_sdk_verifiedpermissions::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_verifiedpermissions::Client>("aws_sdk_verifiedpermissions", context.max_body_bytes(), || {
        let config = aws_sdk_verifiedpermissions::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_verifiedpermissions::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateIdentitySource" | "create_identity_source" => true,
        "CreatePolicy" | "create_policy" => true,
        "CreatePolicyStore" | "create_policy_store" => true,
        "CreatePolicyStoreAlias" | "create_policy_store_alias" => true,
        "CreatePolicyTemplate" | "create_policy_template" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateIdentitySource" | "create_identity_source" => op_create_identity_source::invoke(context, input).await,
        "CreatePolicy" | "create_policy" => op_create_policy::invoke(context, input).await,
        "CreatePolicyStore" | "create_policy_store" => op_create_policy_store::invoke(context, input).await,
        "CreatePolicyStoreAlias" | "create_policy_store_alias" => op_create_policy_store_alias::invoke(context, input).await,
        "CreatePolicyTemplate" | "create_policy_template" => op_create_policy_template::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "verifiedpermissions"))),
    }
}
