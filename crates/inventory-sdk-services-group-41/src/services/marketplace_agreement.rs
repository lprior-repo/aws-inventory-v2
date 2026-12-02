use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "marketplace_agreement/op_search_agreements.rs"]
mod op_search_agreements;

fn client(context: &Context) -> Result<aws_sdk_marketplaceagreement::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_marketplaceagreement::Client>("aws_sdk_marketplaceagreement", context.max_body_bytes(), || {
        let config = aws_sdk_marketplaceagreement::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_marketplaceagreement::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "SearchAgreements" | "search_agreements")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "SearchAgreements" | "search_agreements" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_search_agreements::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "marketplace-agreement"))),
    }
}
