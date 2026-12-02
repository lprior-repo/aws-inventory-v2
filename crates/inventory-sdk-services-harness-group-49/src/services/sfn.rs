use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "sfn/op_create_activity.rs"]
mod op_create_activity;
#[path = "sfn/op_create_state_machine.rs"]
mod op_create_state_machine;
#[path = "sfn/op_create_state_machine_alias.rs"]
mod op_create_state_machine_alias;
#[path = "sfn/op_publish_state_machine_version.rs"]
mod op_publish_state_machine_version;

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
    matches!(operation, "CreateActivity" | "create_activity" | "CreateStateMachine" | "create_state_machine" | "CreateStateMachineAlias" | "create_state_machine_alias" | "PublishStateMachineVersion" | "publish_state_machine_version")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateActivity" | "create_activity" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_activity::invoke(context, input)); future.await }
        "CreateStateMachine" | "create_state_machine" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_state_machine::invoke(context, input)); future.await }
        "CreateStateMachineAlias" | "create_state_machine_alias" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_state_machine_alias::invoke(context, input)); future.await }
        "PublishStateMachineVersion" | "publish_state_machine_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_publish_state_machine_version::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sfn"))),
    }
}
