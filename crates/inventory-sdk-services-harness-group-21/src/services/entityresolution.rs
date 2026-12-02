use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "entityresolution/op_create_id_mapping_workflow.rs"]
mod op_create_id_mapping_workflow;
#[path = "entityresolution/op_create_matching_workflow.rs"]
mod op_create_matching_workflow;
#[path = "entityresolution/op_create_schema_mapping.rs"]
mod op_create_schema_mapping;
#[path = "entityresolution/op_start_matching_job.rs"]
mod op_start_matching_job;

fn client(context: &Context) -> Result<aws_sdk_entityresolution::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_entityresolution::Client>("aws_sdk_entityresolution", context.max_body_bytes(), || {
        let config = aws_sdk_entityresolution::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_entityresolution::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateIdMappingWorkflow" | "create_id_mapping_workflow" | "CreateMatchingWorkflow" | "create_matching_workflow" | "CreateSchemaMapping" | "create_schema_mapping" | "StartMatchingJob" | "start_matching_job")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateIdMappingWorkflow" | "create_id_mapping_workflow" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_id_mapping_workflow::invoke(context, input)); future.await }
        "CreateMatchingWorkflow" | "create_matching_workflow" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_matching_workflow::invoke(context, input)); future.await }
        "CreateSchemaMapping" | "create_schema_mapping" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_schema_mapping::invoke(context, input)); future.await }
        "StartMatchingJob" | "start_matching_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_matching_job::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "entityresolution"))),
    }
}
