use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "ssm/op_describe_activations.rs"]
mod op_describe_activations;
#[path = "ssm/op_describe_instance_information.rs"]
mod op_describe_instance_information;
#[path = "ssm/op_describe_inventory_deletions.rs"]
mod op_describe_inventory_deletions;
#[path = "ssm/op_describe_maintenance_window_targets.rs"]
mod op_describe_maintenance_window_targets;
#[path = "ssm/op_describe_maintenance_window_tasks.rs"]
mod op_describe_maintenance_window_tasks;
#[path = "ssm/op_describe_maintenance_windows.rs"]
mod op_describe_maintenance_windows;
#[path = "ssm/op_describe_parameters.rs"]
mod op_describe_parameters;
#[path = "ssm/op_describe_patch_baselines.rs"]
mod op_describe_patch_baselines;
#[path = "ssm/op_describe_patch_groups.rs"]
mod op_describe_patch_groups;
#[path = "ssm/op_list_association_versions.rs"]
mod op_list_association_versions;
#[path = "ssm/op_list_associations.rs"]
mod op_list_associations;
#[path = "ssm/op_list_cloud_connectors.rs"]
mod op_list_cloud_connectors;
#[path = "ssm/op_list_compliance_summaries.rs"]
mod op_list_compliance_summaries;
#[path = "ssm/op_list_documents.rs"]
mod op_list_documents;
#[path = "ssm/op_list_ops_metadata.rs"]
mod op_list_ops_metadata;
#[path = "ssm/op_list_resource_compliance_summaries.rs"]
mod op_list_resource_compliance_summaries;
#[path = "ssm/op_list_resource_data_sync.rs"]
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
    match operation {
        "DescribeActivations" | "describe_activations" => true,
        "DescribeInstanceInformation" | "describe_instance_information" => true,
        "DescribeInventoryDeletions" | "describe_inventory_deletions" => true,
        "DescribeMaintenanceWindowTargets" | "describe_maintenance_window_targets" => true,
        "DescribeMaintenanceWindowTasks" | "describe_maintenance_window_tasks" => true,
        "DescribeMaintenanceWindows" | "describe_maintenance_windows" => true,
        "DescribeParameters" | "describe_parameters" => true,
        "DescribePatchBaselines" | "describe_patch_baselines" => true,
        "DescribePatchGroups" | "describe_patch_groups" => true,
        "ListAssociationVersions" | "list_association_versions" => true,
        "ListAssociations" | "list_associations" => true,
        "ListCloudConnectors" | "list_cloud_connectors" => true,
        "ListComplianceSummaries" | "list_compliance_summaries" => true,
        "ListDocuments" | "list_documents" => true,
        "ListOpsMetadata" | "list_ops_metadata" => true,
        "ListResourceComplianceSummaries" | "list_resource_compliance_summaries" => true,
        "ListResourceDataSync" | "list_resource_data_sync" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeActivations" | "describe_activations" => op_describe_activations::invoke(context, input).await,
        "DescribeInstanceInformation" | "describe_instance_information" => op_describe_instance_information::invoke(context, input).await,
        "DescribeInventoryDeletions" | "describe_inventory_deletions" => op_describe_inventory_deletions::invoke(context, input).await,
        "DescribeMaintenanceWindowTargets" | "describe_maintenance_window_targets" => op_describe_maintenance_window_targets::invoke(context, input).await,
        "DescribeMaintenanceWindowTasks" | "describe_maintenance_window_tasks" => op_describe_maintenance_window_tasks::invoke(context, input).await,
        "DescribeMaintenanceWindows" | "describe_maintenance_windows" => op_describe_maintenance_windows::invoke(context, input).await,
        "DescribeParameters" | "describe_parameters" => op_describe_parameters::invoke(context, input).await,
        "DescribePatchBaselines" | "describe_patch_baselines" => op_describe_patch_baselines::invoke(context, input).await,
        "DescribePatchGroups" | "describe_patch_groups" => op_describe_patch_groups::invoke(context, input).await,
        "ListAssociationVersions" | "list_association_versions" => op_list_association_versions::invoke(context, input).await,
        "ListAssociations" | "list_associations" => op_list_associations::invoke(context, input).await,
        "ListCloudConnectors" | "list_cloud_connectors" => op_list_cloud_connectors::invoke(context, input).await,
        "ListComplianceSummaries" | "list_compliance_summaries" => op_list_compliance_summaries::invoke(context, input).await,
        "ListDocuments" | "list_documents" => op_list_documents::invoke(context, input).await,
        "ListOpsMetadata" | "list_ops_metadata" => op_list_ops_metadata::invoke(context, input).await,
        "ListResourceComplianceSummaries" | "list_resource_compliance_summaries" => op_list_resource_compliance_summaries::invoke(context, input).await,
        "ListResourceDataSync" | "list_resource_data_sync" => op_list_resource_data_sync::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ssm"))),
    }
}
