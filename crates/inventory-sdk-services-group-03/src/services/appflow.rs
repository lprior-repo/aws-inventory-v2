use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "appflow/op_describe_connector_profiles.rs"]
mod op_describe_connector_profiles;
#[path = "appflow/op_describe_flow.rs"]
mod op_describe_flow;
#[path = "appflow/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "appflow/op_list_flows.rs"]
mod op_list_flows;

fn client(context: &Context) -> Result<aws_sdk_appflow::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_appflow::Client>("aws_sdk_appflow", context.max_body_bytes(), || {
        let config = aws_sdk_appflow::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_appflow::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "DescribeConnectorProfiles" | "describe_connector_profiles" => true,
        "DescribeFlow" | "describe_flow" => true,
        "ListConnectors" | "list_connectors" => true,
        "ListFlows" | "list_flows" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeConnectorProfiles" | "describe_connector_profiles" => op_describe_connector_profiles::invoke(context, input).await,
        "DescribeFlow" | "describe_flow" => op_describe_flow::invoke(context, input).await,
        "ListConnectors" | "list_connectors" => op_list_connectors::invoke(context, input).await,
        "ListFlows" | "list_flows" => op_list_flows::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "appflow"))),
    }
}
