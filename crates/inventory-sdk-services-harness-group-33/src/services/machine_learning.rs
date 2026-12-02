use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "machine_learning/op_create_data_source_from_s3.rs"]
mod op_create_data_source_from_s3;
#[path = "machine_learning/op_create_ml_model.rs"]
mod op_create_ml_model;

fn client(context: &Context) -> Result<aws_sdk_machinelearning::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_machinelearning::Client>("aws_sdk_machinelearning", context.max_body_bytes(), || {
        let config = aws_sdk_machinelearning::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_machinelearning::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDataSourceFromS3" | "create_data_source_from_s3" | "CreateMLModel" | "create_ml_model")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDataSourceFromS3" | "create_data_source_from_s3" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_source_from_s3::invoke(context, input)); future.await }
        "CreateMLModel" | "create_ml_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_ml_model::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "machine-learning"))),
    }
}
