use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudsearch/op_describe_domains.rs"]
mod op_describe_domains;

fn client(context: &Context) -> Result<aws_sdk_cloudsearch::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudsearch::Client>("aws_sdk_cloudsearch", context.max_body_bytes(), || {
        let config = aws_sdk_cloudsearch::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudsearch::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeDomains" | "describe_domains")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeDomains" | "describe_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_domains::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudsearch"))),
    }
}
