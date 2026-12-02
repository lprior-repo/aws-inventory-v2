use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "snowball/op_create_address.rs"]
mod op_create_address;
#[path = "snowball/op_create_cluster.rs"]
mod op_create_cluster;
#[path = "snowball/op_create_long_term_pricing.rs"]
mod op_create_long_term_pricing;

fn client(context: &Context) -> Result<aws_sdk_snowball::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_snowball::Client>("aws_sdk_snowball", context.max_body_bytes(), || {
        let config = aws_sdk_snowball::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_snowball::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAddress" | "create_address" | "CreateCluster" | "create_cluster" | "CreateLongTermPricing" | "create_long_term_pricing")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAddress" | "create_address" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_address::invoke(context, input)); future.await }
        "CreateCluster" | "create_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster::invoke(context, input)); future.await }
        "CreateLongTermPricing" | "create_long_term_pricing" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_long_term_pricing::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "snowball"))),
    }
}
