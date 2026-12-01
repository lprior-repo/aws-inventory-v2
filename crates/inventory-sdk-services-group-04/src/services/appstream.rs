use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeAppBlockBuilders" | "describe_app_block_builders" => true,
        "DescribeAppBlocks" | "describe_app_blocks" => true,
        "DescribeApplications" | "describe_applications" => true,
        "DescribeDirectoryConfigs" | "describe_directory_configs" => true,
        "DescribeEntitlements" | "describe_entitlements" => true,
        "DescribeFleets" | "describe_fleets" => true,
        "DescribeImageBuilders" | "describe_image_builders" => true,
        "DescribeImages" | "describe_images" => true,
        "DescribeStacks" | "describe_stacks" => true,
        "DescribeUsageReportSubscriptions" | "describe_usage_report_subscriptions" => true,
        "ListExportImageTasks" | "list_export_image_tasks" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAppBlockBuilders" | "describe_app_block_builders" => op_describe_app_block_builders::invoke(context, input).await,
        "DescribeAppBlocks" | "describe_app_blocks" => op_describe_app_blocks::invoke(context, input).await,
        "DescribeApplications" | "describe_applications" => op_describe_applications::invoke(context, input).await,
        "DescribeDirectoryConfigs" | "describe_directory_configs" => op_describe_directory_configs::invoke(context, input).await,
        "DescribeEntitlements" | "describe_entitlements" => op_describe_entitlements::invoke(context, input).await,
        "DescribeFleets" | "describe_fleets" => op_describe_fleets::invoke(context, input).await,
        "DescribeImageBuilders" | "describe_image_builders" => op_describe_image_builders::invoke(context, input).await,
        "DescribeImages" | "describe_images" => op_describe_images::invoke(context, input).await,
        "DescribeStacks" | "describe_stacks" => op_describe_stacks::invoke(context, input).await,
        "DescribeUsageReportSubscriptions" | "describe_usage_report_subscriptions" => op_describe_usage_report_subscriptions::invoke(context, input).await,
        "ListExportImageTasks" | "list_export_image_tasks" => op_list_export_image_tasks::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appstream"))),
    }
}
