use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "lambda_core/op_create_network_connector.rs"]
mod op_create_network_connector;

fn client(context: &Context) -> Result<aws_sdk_lambdacore::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lambdacore::Client>("aws_sdk_lambdacore", context.max_body_bytes(), || {
        let config = aws_sdk_lambdacore::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lambdacore::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateNetworkConnector" | "create_network_connector" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateNetworkConnector" | "create_network_connector" => op_create_network_connector::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda-core"))),
    }
}
