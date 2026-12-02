use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "supplychain/op_create_data_lake_dataset.rs"]
mod op_create_data_lake_dataset;
#[path = "supplychain/op_create_data_lake_namespace.rs"]
mod op_create_data_lake_namespace;
#[path = "supplychain/op_create_instance.rs"]
mod op_create_instance;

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
    matches!(operation, "CreateDataLakeDataset" | "create_data_lake_dataset" | "CreateDataLakeNamespace" | "create_data_lake_namespace" | "CreateInstance" | "create_instance")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataLakeDataset" | "create_data_lake_dataset" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_lake_dataset::invoke(context, input)); future.await }
        "CreateDataLakeNamespace" | "create_data_lake_namespace" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_lake_namespace::invoke(context, input)); future.await }
        "CreateInstance" | "create_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_instance::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "supplychain"))),
    }
}
