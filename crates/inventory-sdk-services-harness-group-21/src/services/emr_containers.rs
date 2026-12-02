use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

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
    matches!(operation, "CreateSecurityConfiguration" | "create_security_configuration" | "CreateVirtualCluster" | "create_virtual_cluster")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSecurityConfiguration" | "create_security_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_security_configuration::invoke(context, input)); future.await }
        "CreateVirtualCluster" | "create_virtual_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_virtual_cluster::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr-containers"))),
    }
}
