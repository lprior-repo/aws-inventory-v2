use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "supplychain/op_list_data_lake_datasets.rs"]
mod op_list_data_lake_datasets;
#[path = "supplychain/op_list_data_lake_namespaces.rs"]
mod op_list_data_lake_namespaces;
#[path = "supplychain/op_list_instances.rs"]
mod op_list_instances;
#[path = "supplychain/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_supplychain::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_supplychain::Client>("aws_sdk_supplychain", context.max_body_bytes(), || {
        let config = aws_sdk_supplychain::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_supplychain::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListDataLakeDatasets" | "list_data_lake_datasets" | "ListDataLakeNamespaces" | "list_data_lake_namespaces" | "ListInstances" | "list_instances" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListDataLakeDatasets" | "list_data_lake_datasets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_lake_datasets::invoke(context, input)); future.await }
        "ListDataLakeNamespaces" | "list_data_lake_namespaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_data_lake_namespaces::invoke(context, input)); future.await }
        "ListInstances" | "list_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instances::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "supplychain"))),
    }
}
