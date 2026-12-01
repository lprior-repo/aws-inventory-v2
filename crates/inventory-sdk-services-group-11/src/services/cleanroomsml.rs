use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "cleanroomsml/op_get_audience_model.rs"]
mod op_get_audience_model;
#[path = "cleanroomsml/op_get_configured_model_algorithm.rs"]
mod op_get_configured_model_algorithm;
#[path = "cleanroomsml/op_list_audience_generation_jobs.rs"]
mod op_list_audience_generation_jobs;
#[path = "cleanroomsml/op_list_audience_models.rs"]
mod op_list_audience_models;
#[path = "cleanroomsml/op_list_configured_audience_models.rs"]
mod op_list_configured_audience_models;
#[path = "cleanroomsml/op_list_configured_model_algorithms.rs"]
mod op_list_configured_model_algorithms;
#[path = "cleanroomsml/op_list_training_datasets.rs"]
mod op_list_training_datasets;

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
        "GetAudienceModel" | "get_audience_model" => true,
        "GetConfiguredModelAlgorithm" | "get_configured_model_algorithm" => true,
        "ListAudienceGenerationJobs" | "list_audience_generation_jobs" => true,
        "ListAudienceModels" | "list_audience_models" => true,
        "ListConfiguredAudienceModels" | "list_configured_audience_models" => true,
        "ListConfiguredModelAlgorithms" | "list_configured_model_algorithms" => true,
        "ListTrainingDatasets" | "list_training_datasets" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAudienceModel" | "get_audience_model" => op_get_audience_model::invoke(context, input).await,
        "GetConfiguredModelAlgorithm" | "get_configured_model_algorithm" => op_get_configured_model_algorithm::invoke(context, input).await,
        "ListAudienceGenerationJobs" | "list_audience_generation_jobs" => op_list_audience_generation_jobs::invoke(context, input).await,
        "ListAudienceModels" | "list_audience_models" => op_list_audience_models::invoke(context, input).await,
        "ListConfiguredAudienceModels" | "list_configured_audience_models" => op_list_configured_audience_models::invoke(context, input).await,
        "ListConfiguredModelAlgorithms" | "list_configured_model_algorithms" => op_list_configured_model_algorithms::invoke(context, input).await,
        "ListTrainingDatasets" | "list_training_datasets" => op_list_training_datasets::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cleanroomsml"))),
    }
}
