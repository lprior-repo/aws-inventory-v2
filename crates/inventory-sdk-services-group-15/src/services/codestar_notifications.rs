use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "codestar_notifications/op_describe_notification_rule.rs"]
mod op_describe_notification_rule;
#[path = "codestar_notifications/op_list_notification_rules.rs"]
mod op_list_notification_rules;

fn client(context: &Context) -> Result<aws_sdk_codestarnotifications::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codestarnotifications::Client>("aws_sdk_codestarnotifications", context.max_body_bytes(), || {
        let config = aws_sdk_codestarnotifications::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codestarnotifications::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeNotificationRule" | "describe_notification_rule" | "ListNotificationRules" | "list_notification_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeNotificationRule" | "describe_notification_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_notification_rule::invoke(context, input)); future.await }
        "ListNotificationRules" | "list_notification_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_notification_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codestar-notifications"))),
    }
}
