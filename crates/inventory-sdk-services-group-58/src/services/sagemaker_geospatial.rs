use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListEarthObservationJobs" | "list_earth_observation_jobs" | "ListTagsForResource" | "list_tags_for_resource" | "ListVectorEnrichmentJobs" | "list_vector_enrichment_jobs")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEarthObservationJobs" | "list_earth_observation_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_earth_observation_jobs::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListVectorEnrichmentJobs" | "list_vector_enrichment_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vector_enrichment_jobs::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sagemaker-geospatial"))),
    }
}
