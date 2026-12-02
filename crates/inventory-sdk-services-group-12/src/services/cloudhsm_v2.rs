use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "cloudhsm_v2/op_describe_backups.rs"]
mod op_describe_backups;
#[path = "cloudhsm_v2/op_describe_clusters.rs"]
mod op_describe_clusters;

fn client(context: &Context) -> Result<aws_sdk_cloudhsmv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cloudhsmv2::Client>("aws_sdk_cloudhsmv2", context.max_body_bytes(), || {
        let config = aws_sdk_cloudhsmv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cloudhsmv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeBackups" | "describe_backups" | "DescribeClusters" | "describe_clusters")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBackups" | "describe_backups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_backups::invoke(context, input)); future.await }
        "DescribeClusters" | "describe_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_clusters::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cloudhsm-v2"))),
    }
}
