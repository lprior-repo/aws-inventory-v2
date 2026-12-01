use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListEngagements" | "list_engagements" => true,
        "ListSolutions" | "list_solutions" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEngagements" | "list_engagements" => op_list_engagements::invoke(context, input).await,
        "ListSolutions" | "list_solutions" => op_list_solutions::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "partnercentral-selling"))),
    }
}
