use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "sagemaker_geospatial/op_list_earth_observation_jobs.rs"]
mod op_list_earth_observation_jobs;
#[path = "sagemaker_geospatial/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "sagemaker_geospatial/op_list_vector_enrichment_jobs.rs"]
mod op_list_vector_enrichment_jobs;

fn client(context: &Context) -> Result<aws_sdk_sagemakergeospatial::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_sagemakergeospatial::Client>("aws_sdk_sagemakergeospatial", context.max_body_bytes(), || {
        let config = aws_sdk_sagemakergeospatial::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_sagemakergeospatial::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListEarthObservationJobs" | "list_earth_observation_jobs" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListVectorEnrichmentJobs" | "list_vector_enrichment_jobs" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEarthObservationJobs" | "list_earth_observation_jobs" => op_list_earth_observation_jobs::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListVectorEnrichmentJobs" | "list_vector_enrichment_jobs" => op_list_vector_enrichment_jobs::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sagemaker-geospatial"))),
    }
}
