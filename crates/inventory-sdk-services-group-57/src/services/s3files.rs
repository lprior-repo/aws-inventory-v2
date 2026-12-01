use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "s3files/op_list_access_points.rs"]
mod op_list_access_points;
#[path = "s3files/op_list_file_systems.rs"]
mod op_list_file_systems;
#[path = "s3files/op_list_mount_targets.rs"]
mod op_list_mount_targets;

fn client(context: &Context) -> Result<aws_sdk_s3files::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3files::Client>("aws_sdk_s3files", context.max_body_bytes(), || {
        let config = aws_sdk_s3files::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_s3files::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAccessPoints" | "list_access_points" => true,
        "ListFileSystems" | "list_file_systems" => true,
        "ListMountTargets" | "list_mount_targets" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccessPoints" | "list_access_points" => op_list_access_points::invoke(context, input).await,
        "ListFileSystems" | "list_file_systems" => op_list_file_systems::invoke(context, input).await,
        "ListMountTargets" | "list_mount_targets" => op_list_mount_targets::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3files"))),
    }
}
