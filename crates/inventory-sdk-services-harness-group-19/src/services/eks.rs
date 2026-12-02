use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "eks/op_create_cluster.rs"]
mod op_create_cluster;
#[path = "eks/op_create_pod_identity_association.rs"]
mod op_create_pod_identity_association;

fn client(context: &Context) -> Result<aws_sdk_eks::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_eks::Client>("aws_sdk_eks", context.max_body_bytes(), || {
        let config = aws_sdk_eks::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_eks::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCluster" | "create_cluster" | "CreatePodIdentityAssociation" | "create_pod_identity_association")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCluster" | "create_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster::invoke(context, input)); future.await }
        "CreatePodIdentityAssociation" | "create_pod_identity_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_pod_identity_association::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "eks"))),
    }
}
