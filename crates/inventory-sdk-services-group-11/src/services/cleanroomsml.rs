use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetAudienceModel" | "get_audience_model" | "GetConfiguredModelAlgorithm" | "get_configured_model_algorithm" | "ListAudienceGenerationJobs" | "list_audience_generation_jobs" | "ListAudienceModels" | "list_audience_models" | "ListConfiguredAudienceModels" | "list_configured_audience_models" | "ListConfiguredModelAlgorithms" | "list_configured_model_algorithms" | "ListTrainingDatasets" | "list_training_datasets")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAudienceModel" | "get_audience_model" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_audience_model::invoke(context, input)); future.await }
        "GetConfiguredModelAlgorithm" | "get_configured_model_algorithm" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_configured_model_algorithm::invoke(context, input)); future.await }
        "ListAudienceGenerationJobs" | "list_audience_generation_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_audience_generation_jobs::invoke(context, input)); future.await }
        "ListAudienceModels" | "list_audience_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_audience_models::invoke(context, input)); future.await }
        "ListConfiguredAudienceModels" | "list_configured_audience_models" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configured_audience_models::invoke(context, input)); future.await }
        "ListConfiguredModelAlgorithms" | "list_configured_model_algorithms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configured_model_algorithms::invoke(context, input)); future.await }
        "ListTrainingDatasets" | "list_training_datasets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_training_datasets::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "cleanroomsml"))),
    }
}
