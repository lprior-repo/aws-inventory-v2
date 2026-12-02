use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "entityresolution/op_list_id_mapping_jobs.rs"]
mod op_list_id_mapping_jobs;
#[path = "entityresolution/op_list_id_mapping_workflows.rs"]
mod op_list_id_mapping_workflows;
#[path = "entityresolution/op_list_id_namespaces.rs"]
mod op_list_id_namespaces;
#[path = "entityresolution/op_list_matching_jobs.rs"]
mod op_list_matching_jobs;
#[path = "entityresolution/op_list_matching_workflows.rs"]
mod op_list_matching_workflows;
#[path = "entityresolution/op_list_schema_mappings.rs"]
mod op_list_schema_mappings;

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
    matches!(operation, "ListIdMappingJobs" | "list_id_mapping_jobs" | "ListIdMappingWorkflows" | "list_id_mapping_workflows" | "ListIdNamespaces" | "list_id_namespaces" | "ListMatchingJobs" | "list_matching_jobs" | "ListMatchingWorkflows" | "list_matching_workflows" | "ListSchemaMappings" | "list_schema_mappings")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListIdMappingJobs" | "list_id_mapping_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_id_mapping_jobs::invoke(context, input)); future.await }
        "ListIdMappingWorkflows" | "list_id_mapping_workflows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_id_mapping_workflows::invoke(context, input)); future.await }
        "ListIdNamespaces" | "list_id_namespaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_id_namespaces::invoke(context, input)); future.await }
        "ListMatchingJobs" | "list_matching_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_matching_jobs::invoke(context, input)); future.await }
        "ListMatchingWorkflows" | "list_matching_workflows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_matching_workflows::invoke(context, input)); future.await }
        "ListSchemaMappings" | "list_schema_mappings" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_schema_mappings::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "entityresolution"))),
    }
}
