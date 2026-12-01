use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "efs/op_describe_access_points.rs"]
mod op_describe_access_points;
#[path = "efs/op_describe_file_systems.rs"]
mod op_describe_file_systems;
#[path = "efs/op_describe_mount_targets.rs"]
mod op_describe_mount_targets;
#[path = "efs/op_describe_replication_configurations.rs"]
mod op_describe_replication_configurations;

fn client(context: &Context) -> Result<aws_sdk_efs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_efs::Client>("aws_sdk_efs", context.max_body_bytes(), || {
        let config = aws_sdk_efs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_efs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeAccessPoints" | "describe_access_points" => true,
        "DescribeFileSystems" | "describe_file_systems" => true,
        "DescribeMountTargets" | "describe_mount_targets" => true,
        "DescribeReplicationConfigurations" | "describe_replication_configurations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccessPoints" | "describe_access_points" => op_describe_access_points::invoke(context, input).await,
        "DescribeFileSystems" | "describe_file_systems" => op_describe_file_systems::invoke(context, input).await,
        "DescribeMountTargets" | "describe_mount_targets" => op_describe_mount_targets::invoke(context, input).await,
        "DescribeReplicationConfigurations" | "describe_replication_configurations" => op_describe_replication_configurations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "efs"))),
    }
}
