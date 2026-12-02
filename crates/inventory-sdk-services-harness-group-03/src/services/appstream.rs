use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateAppBlock" | "create_app_block" | "CreateAppBlockBuilder" | "create_app_block_builder" | "CreateApplication" | "create_application" | "CreateFleet" | "create_fleet" | "CreateStack" | "create_stack" | "CreateUsageReportSubscription" | "create_usage_report_subscription")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAppBlock" | "create_app_block" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_app_block::invoke(context, input)); future.await }
        "CreateAppBlockBuilder" | "create_app_block_builder" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_app_block_builder::invoke(context, input)); future.await }
        "CreateApplication" | "create_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_application::invoke(context, input)); future.await }
        "CreateFleet" | "create_fleet" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_fleet::invoke(context, input)); future.await }
        "CreateStack" | "create_stack" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_stack::invoke(context, input)); future.await }
        "CreateUsageReportSubscription" | "create_usage_report_subscription" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_usage_report_subscription::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appstream"))),
    }
}
