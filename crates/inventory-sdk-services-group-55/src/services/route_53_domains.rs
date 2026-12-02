use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "route_53_domains/op_list_domains.rs"]
mod op_list_domains;
#[path = "route_53_domains/op_list_tags_for_domain.rs"]
mod op_list_tags_for_domain;

fn client(context: &Context) -> Result<aws_sdk_route53domains::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53domains::Client>("aws_sdk_route53domains", context.max_body_bytes(), || {
        let config = aws_sdk_route53domains::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53domains::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDomains" | "list_domains" | "ListTagsForDomain" | "list_tags_for_domain")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDomains" | "list_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domains::invoke(context, input)); future.await }
        "ListTagsForDomain" | "list_tags_for_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_domain::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route-53-domains"))),
    }
}
