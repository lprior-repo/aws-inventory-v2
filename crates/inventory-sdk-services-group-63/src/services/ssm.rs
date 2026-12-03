use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_activations;
mod op_describe_instance_information;
mod op_describe_inventory_deletions;
mod op_describe_maintenance_window_targets;
mod op_describe_maintenance_window_tasks;
mod op_describe_maintenance_windows;
mod op_describe_parameters;
mod op_describe_patch_baselines;
mod op_describe_patch_groups;
mod op_list_association_versions;
mod op_list_associations;
mod op_list_cloud_connectors;
mod op_list_compliance_summaries;
mod op_list_documents;
mod op_list_ops_metadata;
mod op_list_resource_compliance_summaries;
mod op_list_resource_data_sync;

fn client(context: &Context) -> Result<aws_sdk_ssm::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssm::Client>("aws_sdk_ssm", context.max_body_bytes(), || {
        let config = aws_sdk_ssm::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssm::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeActivations" | "describe_activations" | "DescribeInstanceInformation" | "describe_instance_information" | "DescribeInventoryDeletions" | "describe_inventory_deletions" | "DescribeMaintenanceWindowTargets" | "describe_maintenance_window_targets" | "DescribeMaintenanceWindowTasks" | "describe_maintenance_window_tasks" | "DescribeMaintenanceWindows" | "describe_maintenance_windows" | "DescribeParameters" | "describe_parameters" | "DescribePatchBaselines" | "describe_patch_baselines" | "DescribePatchGroups" | "describe_patch_groups" | "ListAssociationVersions" | "list_association_versions" | "ListAssociations" | "list_associations" | "ListCloudConnectors" | "list_cloud_connectors" | "ListComplianceSummaries" | "list_compliance_summaries" | "ListDocuments" | "list_documents" | "ListOpsMetadata" | "list_ops_metadata" | "ListResourceComplianceSummaries" | "list_resource_compliance_summaries" | "ListResourceDataSync" | "list_resource_data_sync")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeActivations" | "describe_activations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_activations::invoke(context, input)); future.await }
        "DescribeInstanceInformation" | "describe_instance_information" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_instance_information::invoke(context, input)); future.await }
        "DescribeInventoryDeletions" | "describe_inventory_deletions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_inventory_deletions::invoke(context, input)); future.await }
        "DescribeMaintenanceWindowTargets" | "describe_maintenance_window_targets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_maintenance_window_targets::invoke(context, input)); future.await }
        "DescribeMaintenanceWindowTasks" | "describe_maintenance_window_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_maintenance_window_tasks::invoke(context, input)); future.await }
        "DescribeMaintenanceWindows" | "describe_maintenance_windows" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_maintenance_windows::invoke(context, input)); future.await }
        "DescribeParameters" | "describe_parameters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_parameters::invoke(context, input)); future.await }
        "DescribePatchBaselines" | "describe_patch_baselines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_patch_baselines::invoke(context, input)); future.await }
        "DescribePatchGroups" | "describe_patch_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_patch_groups::invoke(context, input)); future.await }
        "ListAssociationVersions" | "list_association_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_association_versions::invoke(context, input)); future.await }
        "ListAssociations" | "list_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_associations::invoke(context, input)); future.await }
        "ListCloudConnectors" | "list_cloud_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cloud_connectors::invoke(context, input)); future.await }
        "ListComplianceSummaries" | "list_compliance_summaries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_compliance_summaries::invoke(context, input)); future.await }
        "ListDocuments" | "list_documents" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_documents::invoke(context, input)); future.await }
        "ListOpsMetadata" | "list_ops_metadata" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_ops_metadata::invoke(context, input)); future.await }
        "ListResourceComplianceSummaries" | "list_resource_compliance_summaries" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_compliance_summaries::invoke(context, input)); future.await }
        "ListResourceDataSync" | "list_resource_data_sync" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_resource_data_sync::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm"))),
    }
}
