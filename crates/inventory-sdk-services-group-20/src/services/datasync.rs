use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "datasync/op_describe_location_azure_blob.rs"]
mod op_describe_location_azure_blob;
#[path = "datasync/op_describe_location_fsx_lustre.rs"]
mod op_describe_location_fsx_lustre;
#[path = "datasync/op_describe_location_fsx_windows.rs"]
mod op_describe_location_fsx_windows;
#[path = "datasync/op_describe_location_s3.rs"]
mod op_describe_location_s3;
#[path = "datasync/op_list_agents.rs"]
mod op_list_agents;
#[path = "datasync/op_list_locations.rs"]
mod op_list_locations;
#[path = "datasync/op_list_task_executions.rs"]
mod op_list_task_executions;
#[path = "datasync/op_list_tasks.rs"]
mod op_list_tasks;

fn client(context: &Context) -> Result<aws_sdk_datasync::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_datasync::Client>("aws_sdk_datasync", context.max_body_bytes(), || {
        let config = aws_sdk_datasync::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_datasync::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeLocationAzureBlob" | "describe_location_azure_blob" => true,
        "DescribeLocationFsxLustre" | "describe_location_fsx_lustre" => true,
        "DescribeLocationFsxWindows" | "describe_location_fsx_windows" => true,
        "DescribeLocationS3" | "describe_location_s3" => true,
        "ListAgents" | "list_agents" => true,
        "ListLocations" | "list_locations" => true,
        "ListTaskExecutions" | "list_task_executions" => true,
        "ListTasks" | "list_tasks" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeLocationAzureBlob" | "describe_location_azure_blob" => op_describe_location_azure_blob::invoke(context, input).await,
        "DescribeLocationFsxLustre" | "describe_location_fsx_lustre" => op_describe_location_fsx_lustre::invoke(context, input).await,
        "DescribeLocationFsxWindows" | "describe_location_fsx_windows" => op_describe_location_fsx_windows::invoke(context, input).await,
        "DescribeLocationS3" | "describe_location_s3" => op_describe_location_s3::invoke(context, input).await,
        "ListAgents" | "list_agents" => op_list_agents::invoke(context, input).await,
        "ListLocations" | "list_locations" => op_list_locations::invoke(context, input).await,
        "ListTaskExecutions" | "list_task_executions" => op_list_task_executions::invoke(context, input).await,
        "ListTasks" | "list_tasks" => op_list_tasks::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "datasync"))),
    }
}
