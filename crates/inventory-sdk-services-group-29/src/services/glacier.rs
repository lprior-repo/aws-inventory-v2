use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "glacier/op_list_provisioned_capacity.rs"]
mod op_list_provisioned_capacity;
#[path = "glacier/op_list_vaults.rs"]
mod op_list_vaults;

fn client(context: &Context) -> Result<aws_sdk_glacier::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_glacier::Client>("aws_sdk_glacier", context.max_body_bytes(), || {
        let config = aws_sdk_glacier::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_glacier::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListProvisionedCapacity" | "list_provisioned_capacity" => true,
        "ListVaults" | "list_vaults" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListProvisionedCapacity" | "list_provisioned_capacity" => op_list_provisioned_capacity::invoke(context, input).await,
        "ListVaults" | "list_vaults" => op_list_vaults::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "glacier"))),
    }
}
