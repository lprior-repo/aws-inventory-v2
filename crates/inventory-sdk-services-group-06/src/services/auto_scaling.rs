use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "auto_scaling/op_describe_auto_scaling_groups.rs"]
mod op_describe_auto_scaling_groups;
#[path = "auto_scaling/op_describe_notification_configurations.rs"]
mod op_describe_notification_configurations;
#[path = "auto_scaling/op_describe_policies.rs"]
mod op_describe_policies;
#[path = "auto_scaling/op_describe_scheduled_actions.rs"]
mod op_describe_scheduled_actions;

fn client(context: &Context) -> Result<aws_sdk_autoscaling::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_autoscaling::Client>("aws_sdk_autoscaling", context.max_body_bytes(), || {
        let config = aws_sdk_autoscaling::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_autoscaling::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAutoScalingGroups" | "describe_auto_scaling_groups" | "DescribeNotificationConfigurations" | "describe_notification_configurations" | "DescribePolicies" | "describe_policies" | "DescribeScheduledActions" | "describe_scheduled_actions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAutoScalingGroups" | "describe_auto_scaling_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_auto_scaling_groups::invoke(context, input)); future.await }
        "DescribeNotificationConfigurations" | "describe_notification_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_notification_configurations::invoke(context, input)); future.await }
        "DescribePolicies" | "describe_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_policies::invoke(context, input)); future.await }
        "DescribeScheduledActions" | "describe_scheduled_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_scheduled_actions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "auto-scaling"))),
    }
}
