use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mq/op_create_broker.rs"]
mod op_create_broker;
#[path = "mq/op_create_configuration.rs"]
mod op_create_configuration;

fn client(context: &Context) -> Result<aws_sdk_mq::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mq::Client>("aws_sdk_mq", context.max_body_bytes(), || {
        let config = aws_sdk_mq::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mq::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateBroker" | "create_broker" | "CreateConfiguration" | "create_configuration")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBroker" | "create_broker" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_broker::invoke(context, input)); future.await }
        "CreateConfiguration" | "create_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configuration::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mq"))),
    }
}
