use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mq/op_describe_broker.rs"]
mod op_describe_broker;
#[path = "mq/op_list_brokers.rs"]
mod op_list_brokers;
#[path = "mq/op_list_configurations.rs"]
mod op_list_configurations;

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
    matches!(operation, "DescribeBroker" | "describe_broker" | "ListBrokers" | "list_brokers" | "ListConfigurations" | "list_configurations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBroker" | "describe_broker" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_broker::invoke(context, input)); future.await }
        "ListBrokers" | "list_brokers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_brokers::invoke(context, input)); future.await }
        "ListConfigurations" | "list_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configurations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mq"))),
    }
}
