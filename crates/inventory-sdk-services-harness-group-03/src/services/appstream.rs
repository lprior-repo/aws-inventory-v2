use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appstream/op_create_app_block.rs"]
mod op_create_app_block;
#[path = "appstream/op_create_app_block_builder.rs"]
mod op_create_app_block_builder;
#[path = "appstream/op_create_application.rs"]
mod op_create_application;
#[path = "appstream/op_create_fleet.rs"]
mod op_create_fleet;
#[path = "appstream/op_create_stack.rs"]
mod op_create_stack;
#[path = "appstream/op_create_usage_report_subscription.rs"]
mod op_create_usage_report_subscription;

fn client(context: &Context) -> Result<aws_sdk_appstream::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appstream::Client>("aws_sdk_appstream", context.max_body_bytes(), || {
        let config = aws_sdk_appstream::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appstream::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAppBlock" | "create_app_block" => true,
        "CreateAppBlockBuilder" | "create_app_block_builder" => true,
        "CreateApplication" | "create_application" => true,
        "CreateFleet" | "create_fleet" => true,
        "CreateStack" | "create_stack" => true,
        "CreateUsageReportSubscription" | "create_usage_report_subscription" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAppBlock" | "create_app_block" => op_create_app_block::invoke(context, input).await,
        "CreateAppBlockBuilder" | "create_app_block_builder" => op_create_app_block_builder::invoke(context, input).await,
        "CreateApplication" | "create_application" => op_create_application::invoke(context, input).await,
        "CreateFleet" | "create_fleet" => op_create_fleet::invoke(context, input).await,
        "CreateStack" | "create_stack" => op_create_stack::invoke(context, input).await,
        "CreateUsageReportSubscription" | "create_usage_report_subscription" => op_create_usage_report_subscription::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appstream"))),
    }
}
