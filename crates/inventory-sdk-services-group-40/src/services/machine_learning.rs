use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "machine_learning/op_describe_batch_predictions.rs"]
mod op_describe_batch_predictions;
#[path = "machine_learning/op_describe_evaluations.rs"]
mod op_describe_evaluations;
#[path = "machine_learning/op_describe_ml_models.rs"]
mod op_describe_ml_models;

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
    matches!(operation, "DescribeBatchPredictions" | "describe_batch_predictions" | "DescribeEvaluations" | "describe_evaluations" | "DescribeMLModels" | "describe_ml_models")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBatchPredictions" | "describe_batch_predictions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_batch_predictions::invoke(context, input)); future.await }
        "DescribeEvaluations" | "describe_evaluations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_evaluations::invoke(context, input)); future.await }
        "DescribeMLModels" | "describe_ml_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_ml_models::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "machine-learning"))),
    }
}
