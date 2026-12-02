use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elb_proxy/op_list_proxies.rs"]
mod op_list_proxies;

fn client(context: &Context) -> Result<aws_sdk_elbproxy::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elbproxy::Client>("aws_sdk_elbproxy", context.max_body_bytes(), || {
        let config = aws_sdk_elbproxy::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elbproxy::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListProxies" | "list_proxies")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListProxies" | "list_proxies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_proxies::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elb-proxy"))),
    }
}
