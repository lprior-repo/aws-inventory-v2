use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "omics/op_get_annotation_store.rs"]
mod op_get_annotation_store;
#[path = "omics/op_get_configuration.rs"]
mod op_get_configuration;
#[path = "omics/op_get_run_cache.rs"]
mod op_get_run_cache;
#[path = "omics/op_get_run_group.rs"]
mod op_get_run_group;
#[path = "omics/op_get_variant_store.rs"]
mod op_get_variant_store;
#[path = "omics/op_list_annotation_store_versions.rs"]
mod op_list_annotation_store_versions;
#[path = "omics/op_list_annotation_stores.rs"]
mod op_list_annotation_stores;
#[path = "omics/op_list_configurations.rs"]
mod op_list_configurations;
#[path = "omics/op_list_reference_stores.rs"]
mod op_list_reference_stores;
#[path = "omics/op_list_references.rs"]
mod op_list_references;
#[path = "omics/op_list_run_caches.rs"]
mod op_list_run_caches;
#[path = "omics/op_list_run_groups.rs"]
mod op_list_run_groups;
#[path = "omics/op_list_sequence_stores.rs"]
mod op_list_sequence_stores;
#[path = "omics/op_list_variant_stores.rs"]
mod op_list_variant_stores;
#[path = "omics/op_list_workflow_versions.rs"]
mod op_list_workflow_versions;
#[path = "omics/op_list_workflows.rs"]
mod op_list_workflows;

fn client(context: &Context) -> Result<aws_sdk_omics::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_omics::Client>("aws_sdk_omics", context.max_body_bytes(), || {
        let config = aws_sdk_omics::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_omics::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetAnnotationStore" | "get_annotation_store" | "GetConfiguration" | "get_configuration" | "GetRunCache" | "get_run_cache" | "GetRunGroup" | "get_run_group" | "GetVariantStore" | "get_variant_store" | "ListAnnotationStoreVersions" | "list_annotation_store_versions" | "ListAnnotationStores" | "list_annotation_stores" | "ListConfigurations" | "list_configurations" | "ListReferenceStores" | "list_reference_stores" | "ListReferences" | "list_references" | "ListRunCaches" | "list_run_caches" | "ListRunGroups" | "list_run_groups" | "ListSequenceStores" | "list_sequence_stores" | "ListVariantStores" | "list_variant_stores" | "ListWorkflowVersions" | "list_workflow_versions" | "ListWorkflows" | "list_workflows")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAnnotationStore" | "get_annotation_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_annotation_store::invoke(context, input)); future.await }
        "GetConfiguration" | "get_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_configuration::invoke(context, input)); future.await }
        "GetRunCache" | "get_run_cache" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_run_cache::invoke(context, input)); future.await }
        "GetRunGroup" | "get_run_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_run_group::invoke(context, input)); future.await }
        "GetVariantStore" | "get_variant_store" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_variant_store::invoke(context, input)); future.await }
        "ListAnnotationStoreVersions" | "list_annotation_store_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_annotation_store_versions::invoke(context, input)); future.await }
        "ListAnnotationStores" | "list_annotation_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_annotation_stores::invoke(context, input)); future.await }
        "ListConfigurations" | "list_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_configurations::invoke(context, input)); future.await }
        "ListReferenceStores" | "list_reference_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_reference_stores::invoke(context, input)); future.await }
        "ListReferences" | "list_references" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_references::invoke(context, input)); future.await }
        "ListRunCaches" | "list_run_caches" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_run_caches::invoke(context, input)); future.await }
        "ListRunGroups" | "list_run_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_run_groups::invoke(context, input)); future.await }
        "ListSequenceStores" | "list_sequence_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sequence_stores::invoke(context, input)); future.await }
        "ListVariantStores" | "list_variant_stores" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_variant_stores::invoke(context, input)); future.await }
        "ListWorkflowVersions" | "list_workflow_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflow_versions::invoke(context, input)); future.await }
        "ListWorkflows" | "list_workflows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workflows::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "omics"))),
    }
}
