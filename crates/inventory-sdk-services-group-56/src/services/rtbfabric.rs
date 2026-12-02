use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "rtbfabric/op_list_requester_gateways.rs"]
mod op_list_requester_gateways;
#[path = "rtbfabric/op_list_responder_gateways.rs"]
mod op_list_responder_gateways;

fn client(context: &Context) -> Result<aws_sdk_rtbfabric::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rtbfabric::Client>("aws_sdk_rtbfabric", context.max_body_bytes(), || {
        let config = aws_sdk_rtbfabric::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rtbfabric::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListRequesterGateways" | "list_requester_gateways" | "ListResponderGateways" | "list_responder_gateways")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListRequesterGateways" | "list_requester_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_requester_gateways::invoke(context, input)); future.await }
        "ListResponderGateways" | "list_responder_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_responder_gateways::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rtbfabric"))),
    }
}
