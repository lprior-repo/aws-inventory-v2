use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "appstream/op_describe_app_block_builders.rs"]
mod op_describe_app_block_builders;
#[path = "appstream/op_describe_app_blocks.rs"]
mod op_describe_app_blocks;
#[path = "appstream/op_describe_applications.rs"]
mod op_describe_applications;
#[path = "appstream/op_describe_directory_configs.rs"]
mod op_describe_directory_configs;
#[path = "appstream/op_describe_entitlements.rs"]
mod op_describe_entitlements;
#[path = "appstream/op_describe_fleets.rs"]
mod op_describe_fleets;
#[path = "appstream/op_describe_image_builders.rs"]
mod op_describe_image_builders;
#[path = "appstream/op_describe_images.rs"]
mod op_describe_images;
#[path = "appstream/op_describe_stacks.rs"]
mod op_describe_stacks;
#[path = "appstream/op_describe_usage_report_subscriptions.rs"]
mod op_describe_usage_report_subscriptions;
#[path = "appstream/op_list_export_image_tasks.rs"]
mod op_list_export_image_tasks;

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
    matches!(operation, "DescribeAppBlockBuilders" | "describe_app_block_builders" | "DescribeAppBlocks" | "describe_app_blocks" | "DescribeApplications" | "describe_applications" | "DescribeDirectoryConfigs" | "describe_directory_configs" | "DescribeEntitlements" | "describe_entitlements" | "DescribeFleets" | "describe_fleets" | "DescribeImageBuilders" | "describe_image_builders" | "DescribeImages" | "describe_images" | "DescribeStacks" | "describe_stacks" | "DescribeUsageReportSubscriptions" | "describe_usage_report_subscriptions" | "ListExportImageTasks" | "list_export_image_tasks")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAppBlockBuilders" | "describe_app_block_builders" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_app_block_builders::invoke(context, input)); future.await }
        "DescribeAppBlocks" | "describe_app_blocks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_app_blocks::invoke(context, input)); future.await }
        "DescribeApplications" | "describe_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_applications::invoke(context, input)); future.await }
        "DescribeDirectoryConfigs" | "describe_directory_configs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_directory_configs::invoke(context, input)); future.await }
        "DescribeEntitlements" | "describe_entitlements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_entitlements::invoke(context, input)); future.await }
        "DescribeFleets" | "describe_fleets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_fleets::invoke(context, input)); future.await }
        "DescribeImageBuilders" | "describe_image_builders" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_image_builders::invoke(context, input)); future.await }
        "DescribeImages" | "describe_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_images::invoke(context, input)); future.await }
        "DescribeStacks" | "describe_stacks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_stacks::invoke(context, input)); future.await }
        "DescribeUsageReportSubscriptions" | "describe_usage_report_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_usage_report_subscriptions::invoke(context, input)); future.await }
        "ListExportImageTasks" | "list_export_image_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_export_image_tasks::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appstream"))),
    }
}
