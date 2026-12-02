use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "customer_profiles/op_get_domain.rs"]
mod op_get_domain;
#[path = "customer_profiles/op_list_domains.rs"]
mod op_list_domains;

fn client(context: &Context) -> Result<aws_sdk_customerprofiles::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_customerprofiles::Client>("aws_sdk_customerprofiles", context.max_body_bytes(), || {
        let config = aws_sdk_customerprofiles::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_customerprofiles::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetDomain" | "get_domain" | "ListDomains" | "list_domains")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDomain" | "get_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain::invoke(context, input)); future.await }
        "ListDomains" | "list_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domains::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "customer-profiles"))),
    }
}
