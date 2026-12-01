use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "iot/op_create_command.rs"]
mod op_create_command;
#[path = "iot/op_create_job.rs"]
mod op_create_job;
#[path = "iot/op_create_thing.rs"]
mod op_create_thing;
#[path = "iot/op_create_topic_rule.rs"]
mod op_create_topic_rule;

fn client(context: &Context) -> Result<aws_sdk_iot::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_iot::Client>("aws_sdk_iot", context.max_body_bytes(), || {
        let config = aws_sdk_iot::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_iot::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateCommand" | "create_command" => true,
        "CreateJob" | "create_job" => true,
        "CreateThing" | "create_thing" => true,
        "CreateTopicRule" | "create_topic_rule" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCommand" | "create_command" => op_create_command::invoke(context, input).await,
        "CreateJob" | "create_job" => op_create_job::invoke(context, input).await,
        "CreateThing" | "create_thing" => op_create_thing::invoke(context, input).await,
        "CreateTopicRule" | "create_topic_rule" => op_create_topic_rule::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "iot"))),
    }
}
