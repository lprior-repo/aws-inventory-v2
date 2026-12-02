use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "dax/op_describe_clusters.rs"]
mod op_describe_clusters;
#[path = "dax/op_describe_parameter_groups.rs"]
mod op_describe_parameter_groups;
#[path = "dax/op_describe_subnet_groups.rs"]
mod op_describe_subnet_groups;

fn client(context: &Context) -> Result<aws_sdk_dax::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_dax::Client>("aws_sdk_dax", context.max_body_bytes(), || {
        let config = aws_sdk_dax::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_dax::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeClusters" | "describe_clusters" | "DescribeParameterGroups" | "describe_parameter_groups" | "DescribeSubnetGroups" | "describe_subnet_groups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeClusters" | "describe_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_clusters::invoke(context, input)); future.await }
        "DescribeParameterGroups" | "describe_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_parameter_groups::invoke(context, input)); future.await }
        "DescribeSubnetGroups" | "describe_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_subnet_groups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dax"))),
    }
}
