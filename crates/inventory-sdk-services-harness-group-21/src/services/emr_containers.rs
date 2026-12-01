use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "emr_containers/op_create_security_configuration.rs"]
mod op_create_security_configuration;
#[path = "emr_containers/op_create_virtual_cluster.rs"]
mod op_create_virtual_cluster;

fn client(context: &Context) -> Result<aws_sdk_emrcontainers::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_emrcontainers::Client>("aws_sdk_emrcontainers", context.max_body_bytes(), || {
        let config = aws_sdk_emrcontainers::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_emrcontainers::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateSecurityConfiguration" | "create_security_configuration" => true,
        "CreateVirtualCluster" | "create_virtual_cluster" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSecurityConfiguration" | "create_security_configuration" => op_create_security_configuration::invoke(context, input).await,
        "CreateVirtualCluster" | "create_virtual_cluster" => op_create_virtual_cluster::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr-containers"))),
    }
}
