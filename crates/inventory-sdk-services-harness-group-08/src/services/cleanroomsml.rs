use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "cleanroomsml/op_create_audience_model.rs"]
mod op_create_audience_model;
#[path = "cleanroomsml/op_create_configured_model_algorithm.rs"]
mod op_create_configured_model_algorithm;
#[path = "cleanroomsml/op_create_training_dataset.rs"]
mod op_create_training_dataset;

fn client(context: &Context) -> Result<aws_sdk_cleanroomsml::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_cleanroomsml::Client>("aws_sdk_cleanroomsml", context.max_body_bytes(), || {
        let config = aws_sdk_cleanroomsml::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_cleanroomsml::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAudienceModel" | "create_audience_model" | "CreateConfiguredModelAlgorithm" | "create_configured_model_algorithm" | "CreateTrainingDataset" | "create_training_dataset")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAudienceModel" | "create_audience_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_audience_model::invoke(context, input)); future.await }
        "CreateConfiguredModelAlgorithm" | "create_configured_model_algorithm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_configured_model_algorithm::invoke(context, input)); future.await }
        "CreateTrainingDataset" | "create_training_dataset" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_training_dataset::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cleanroomsml"))),
    }
}
