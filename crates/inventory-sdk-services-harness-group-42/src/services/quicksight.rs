use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "quicksight/op_create_data_set.rs"]
mod op_create_data_set;
#[path = "quicksight/op_create_data_source.rs"]
mod op_create_data_source;
#[path = "quicksight/op_create_group.rs"]
mod op_create_group;
#[path = "quicksight/op_create_refresh_schedule.rs"]
mod op_create_refresh_schedule;

fn client(context: &Context) -> Result<aws_sdk_quicksight::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_quicksight::Client>("aws_sdk_quicksight", context.max_body_bytes(), || {
        let config = aws_sdk_quicksight::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_quicksight::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDataSet" | "create_data_set" | "CreateDataSource" | "create_data_source" | "CreateGroup" | "create_group" | "CreateRefreshSchedule" | "create_refresh_schedule")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataSet" | "create_data_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_set::invoke(context, input)); future.await }
        "CreateDataSource" | "create_data_source" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_source::invoke(context, input)); future.await }
        "CreateGroup" | "create_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_group::invoke(context, input)); future.await }
        "CreateRefreshSchedule" | "create_refresh_schedule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_refresh_schedule::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "quicksight"))),
    }
}
