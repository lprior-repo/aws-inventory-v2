use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetAnnotationStore" | "get_annotation_store" => true,
        "GetConfiguration" | "get_configuration" => true,
        "GetRunCache" | "get_run_cache" => true,
        "GetRunGroup" | "get_run_group" => true,
        "GetVariantStore" | "get_variant_store" => true,
        "ListAnnotationStoreVersions" | "list_annotation_store_versions" => true,
        "ListAnnotationStores" | "list_annotation_stores" => true,
        "ListConfigurations" | "list_configurations" => true,
        "ListReferenceStores" | "list_reference_stores" => true,
        "ListReferences" | "list_references" => true,
        "ListRunCaches" | "list_run_caches" => true,
        "ListRunGroups" | "list_run_groups" => true,
        "ListSequenceStores" | "list_sequence_stores" => true,
        "ListVariantStores" | "list_variant_stores" => true,
        "ListWorkflowVersions" | "list_workflow_versions" => true,
        "ListWorkflows" | "list_workflows" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetAnnotationStore" | "get_annotation_store" => op_get_annotation_store::invoke(context, input).await,
        "GetConfiguration" | "get_configuration" => op_get_configuration::invoke(context, input).await,
        "GetRunCache" | "get_run_cache" => op_get_run_cache::invoke(context, input).await,
        "GetRunGroup" | "get_run_group" => op_get_run_group::invoke(context, input).await,
        "GetVariantStore" | "get_variant_store" => op_get_variant_store::invoke(context, input).await,
        "ListAnnotationStoreVersions" | "list_annotation_store_versions" => op_list_annotation_store_versions::invoke(context, input).await,
        "ListAnnotationStores" | "list_annotation_stores" => op_list_annotation_stores::invoke(context, input).await,
        "ListConfigurations" | "list_configurations" => op_list_configurations::invoke(context, input).await,
        "ListReferenceStores" | "list_reference_stores" => op_list_reference_stores::invoke(context, input).await,
        "ListReferences" | "list_references" => op_list_references::invoke(context, input).await,
        "ListRunCaches" | "list_run_caches" => op_list_run_caches::invoke(context, input).await,
        "ListRunGroups" | "list_run_groups" => op_list_run_groups::invoke(context, input).await,
        "ListSequenceStores" | "list_sequence_stores" => op_list_sequence_stores::invoke(context, input).await,
        "ListVariantStores" | "list_variant_stores" => op_list_variant_stores::invoke(context, input).await,
        "ListWorkflowVersions" | "list_workflow_versions" => op_list_workflow_versions::invoke(context, input).await,
        "ListWorkflows" | "list_workflows" => op_list_workflows::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "omics"))),
    }
}
