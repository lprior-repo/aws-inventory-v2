use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateListener" | "create_listener" => true,
        "CreateRule" | "create_rule" => true,
        "CreateService" | "create_service" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateListener" | "create_listener" => op_create_listener::invoke(context, input).await,
        "CreateRule" | "create_rule" => op_create_rule::invoke(context, input).await,
        "CreateService" | "create_service" => op_create_service::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "vpc-lattice"))),
    }
}
