use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateDataSet" | "create_data_set" => true,
        "CreateDataSource" | "create_data_source" => true,
        "CreateGroup" | "create_group" => true,
        "CreateRefreshSchedule" | "create_refresh_schedule" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataSet" | "create_data_set" => op_create_data_set::invoke(context, input).await,
        "CreateDataSource" | "create_data_source" => op_create_data_source::invoke(context, input).await,
        "CreateGroup" | "create_group" => op_create_group::invoke(context, input).await,
        "CreateRefreshSchedule" | "create_refresh_schedule" => op_create_refresh_schedule::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "quicksight"))),
    }
}
