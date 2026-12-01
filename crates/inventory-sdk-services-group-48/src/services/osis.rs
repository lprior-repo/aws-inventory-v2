use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "osis/op_list_pipeline_endpoints.rs"]
mod op_list_pipeline_endpoints;
#[path = "osis/op_list_pipelines.rs"]
mod op_list_pipelines;

fn client(context: &Context) -> Result<aws_sdk_osis::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_osis::Client>("aws_sdk_osis", context.max_body_bytes(), || {
        let config = aws_sdk_osis::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_osis::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListPipelineEndpoints" | "list_pipeline_endpoints" => true,
        "ListPipelines" | "list_pipelines" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListPipelineEndpoints" | "list_pipeline_endpoints" => op_list_pipeline_endpoints::invoke(context, input).await,
        "ListPipelines" | "list_pipelines" => op_list_pipelines::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "osis"))),
    }
}
