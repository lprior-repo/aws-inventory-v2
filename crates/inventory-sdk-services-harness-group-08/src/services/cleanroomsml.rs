use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateAudienceModel" | "create_audience_model" => true,
        "CreateConfiguredModelAlgorithm" | "create_configured_model_algorithm" => true,
        "CreateTrainingDataset" | "create_training_dataset" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAudienceModel" | "create_audience_model" => op_create_audience_model::invoke(context, input).await,
        "CreateConfiguredModelAlgorithm" | "create_configured_model_algorithm" => op_create_configured_model_algorithm::invoke(context, input).await,
        "CreateTrainingDataset" | "create_training_dataset" => op_create_training_dataset::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cleanroomsml"))),
    }
}
