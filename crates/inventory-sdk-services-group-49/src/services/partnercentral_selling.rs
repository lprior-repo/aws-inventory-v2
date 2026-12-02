use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "partnercentral_selling/op_list_engagements.rs"]
mod op_list_engagements;
#[path = "partnercentral_selling/op_list_solutions.rs"]
mod op_list_solutions;

fn client(context: &Context) -> Result<aws_sdk_partnercentralselling::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_partnercentralselling::Client>("aws_sdk_partnercentralselling", context.max_body_bytes(), || {
        let config = aws_sdk_partnercentralselling::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_partnercentralselling::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListEngagements" | "list_engagements" | "ListSolutions" | "list_solutions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEngagements" | "list_engagements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_engagements::invoke(context, input)); future.await }
        "ListSolutions" | "list_solutions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_solutions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "partnercentral-selling"))),
    }
}
