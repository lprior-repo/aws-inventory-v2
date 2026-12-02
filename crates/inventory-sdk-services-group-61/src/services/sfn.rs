use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "sfn/op_describe_activity.rs"]
mod op_describe_activity;
#[path = "sfn/op_describe_state_machine_alias.rs"]
mod op_describe_state_machine_alias;
#[path = "sfn/op_list_activities.rs"]
mod op_list_activities;
#[path = "sfn/op_list_state_machine_aliases.rs"]
mod op_list_state_machine_aliases;
#[path = "sfn/op_list_state_machine_versions.rs"]
mod op_list_state_machine_versions;
#[path = "sfn/op_list_state_machines.rs"]
mod op_list_state_machines;

fn client(context: &Context) -> Result<aws_sdk_sfn::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sfn::Client>("aws_sdk_sfn", context.max_body_bytes(), || {
        let config = aws_sdk_sfn::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sfn::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeActivity" | "describe_activity" | "DescribeStateMachineAlias" | "describe_state_machine_alias" | "ListActivities" | "list_activities" | "ListStateMachineAliases" | "list_state_machine_aliases" | "ListStateMachineVersions" | "list_state_machine_versions" | "ListStateMachines" | "list_state_machines")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeActivity" | "describe_activity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_activity::invoke(context, input)); future.await }
        "DescribeStateMachineAlias" | "describe_state_machine_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_state_machine_alias::invoke(context, input)); future.await }
        "ListActivities" | "list_activities" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_activities::invoke(context, input)); future.await }
        "ListStateMachineAliases" | "list_state_machine_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_state_machine_aliases::invoke(context, input)); future.await }
        "ListStateMachineVersions" | "list_state_machine_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_state_machine_versions::invoke(context, input)); future.await }
        "ListStateMachines" | "list_state_machines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_state_machines::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sfn"))),
    }
}
