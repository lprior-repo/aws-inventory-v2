use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "support_app/op_list_slack_channel_configurations.rs"]
mod op_list_slack_channel_configurations;
#[path = "support_app/op_list_slack_workspace_configurations.rs"]
mod op_list_slack_workspace_configurations;

fn client(context: &Context) -> Result<aws_sdk_supportapp::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_supportapp::Client>("aws_sdk_supportapp", context.max_body_bytes(), || {
        let config = aws_sdk_supportapp::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_supportapp::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListSlackChannelConfigurations" | "list_slack_channel_configurations" | "ListSlackWorkspaceConfigurations" | "list_slack_workspace_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListSlackChannelConfigurations" | "list_slack_channel_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_slack_channel_configurations::invoke(context, input)); future.await }
        "ListSlackWorkspaceConfigurations" | "list_slack_workspace_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_slack_workspace_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "support-app"))),
    }
}
