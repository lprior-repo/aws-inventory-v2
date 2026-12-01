use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "greengrass/op_create_group.rs"]
mod op_create_group;
#[path = "greengrass/op_create_group_version.rs"]
mod op_create_group_version;

fn client(context: &Context) -> Result<aws_sdk_greengrass::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_greengrass::Client>("aws_sdk_greengrass", context.max_body_bytes(), || {
        let config = aws_sdk_greengrass::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_greengrass::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateGroup" | "create_group" => true,
        "CreateGroupVersion" | "create_group_version" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateGroup" | "create_group" => op_create_group::invoke(context, input).await,
        "CreateGroupVersion" | "create_group_version" => op_create_group_version::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "greengrass"))),
    }
}
