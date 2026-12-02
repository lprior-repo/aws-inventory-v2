use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elastic_load_balancing/op_describe_load_balancers.rs"]
mod op_describe_load_balancers;

fn client(context: &Context) -> Result<aws_sdk_elasticloadbalancing::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elasticloadbalancing::Client>("aws_sdk_elasticloadbalancing", context.max_body_bytes(), || {
        let config = aws_sdk_elasticloadbalancing::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elasticloadbalancing::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeLoadBalancers" | "describe_load_balancers")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeLoadBalancers" | "describe_load_balancers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_load_balancers::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elastic-load-balancing"))),
    }
}
