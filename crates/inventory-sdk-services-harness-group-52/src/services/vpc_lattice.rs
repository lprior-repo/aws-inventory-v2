use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "vpc_lattice/op_create_listener.rs"]
mod op_create_listener;
#[path = "vpc_lattice/op_create_rule.rs"]
mod op_create_rule;
#[path = "vpc_lattice/op_create_service.rs"]
mod op_create_service;

fn client(context: &Context) -> Result<aws_sdk_vpclattice::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_vpclattice::Client>("aws_sdk_vpclattice", context.max_body_bytes(), || {
        let config = aws_sdk_vpclattice::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_vpclattice::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateListener" | "create_listener" | "CreateRule" | "create_rule" | "CreateService" | "create_service")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateListener" | "create_listener" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_listener::invoke(context, input)); future.await }
        "CreateRule" | "create_rule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_rule::invoke(context, input)); future.await }
        "CreateService" | "create_service" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_service::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "vpc-lattice"))),
    }
}
