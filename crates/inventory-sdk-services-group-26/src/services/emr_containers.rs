use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "emr_containers/op_list_security_configurations.rs"]
mod op_list_security_configurations;
#[path = "emr_containers/op_list_virtual_clusters.rs"]
mod op_list_virtual_clusters;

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
    matches!(operation, "ListSecurityConfigurations" | "list_security_configurations" | "ListVirtualClusters" | "list_virtual_clusters")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListSecurityConfigurations" | "list_security_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_security_configurations::invoke(context, input)); future.await }
        "ListVirtualClusters" | "list_virtual_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_virtual_clusters::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "emr-containers"))),
    }
}
