use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "redshift_serverless/op_list_custom_domain_associations.rs"]
mod op_list_custom_domain_associations;
#[path = "redshift_serverless/op_list_endpoint_access.rs"]
mod op_list_endpoint_access;
#[path = "redshift_serverless/op_list_managed_workgroups.rs"]
mod op_list_managed_workgroups;
#[path = "redshift_serverless/op_list_namespaces.rs"]
mod op_list_namespaces;
#[path = "redshift_serverless/op_list_recovery_points.rs"]
mod op_list_recovery_points;
#[path = "redshift_serverless/op_list_reservations.rs"]
mod op_list_reservations;
#[path = "redshift_serverless/op_list_scheduled_actions.rs"]
mod op_list_scheduled_actions;
#[path = "redshift_serverless/op_list_snapshot_copy_configurations.rs"]
mod op_list_snapshot_copy_configurations;
#[path = "redshift_serverless/op_list_snapshots.rs"]
mod op_list_snapshots;
#[path = "redshift_serverless/op_list_table_restore_status.rs"]
mod op_list_table_restore_status;
#[path = "redshift_serverless/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "redshift_serverless/op_list_usage_limits.rs"]
mod op_list_usage_limits;
#[path = "redshift_serverless/op_list_workgroups.rs"]
mod op_list_workgroups;

fn client(context: &Context) -> Result<aws_sdk_redshiftserverless::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_redshiftserverless::Client>("aws_sdk_redshiftserverless", context.max_body_bytes(), || {
        let config = aws_sdk_redshiftserverless::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_redshiftserverless::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListCustomDomainAssociations" | "list_custom_domain_associations" => true,
        "ListEndpointAccess" | "list_endpoint_access" => true,
        "ListManagedWorkgroups" | "list_managed_workgroups" => true,
        "ListNamespaces" | "list_namespaces" => true,
        "ListRecoveryPoints" | "list_recovery_points" => true,
        "ListReservations" | "list_reservations" => true,
        "ListScheduledActions" | "list_scheduled_actions" => true,
        "ListSnapshotCopyConfigurations" | "list_snapshot_copy_configurations" => true,
        "ListSnapshots" | "list_snapshots" => true,
        "ListTableRestoreStatus" | "list_table_restore_status" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListUsageLimits" | "list_usage_limits" => true,
        "ListWorkgroups" | "list_workgroups" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCustomDomainAssociations" | "list_custom_domain_associations" => op_list_custom_domain_associations::invoke(context, input).await,
        "ListEndpointAccess" | "list_endpoint_access" => op_list_endpoint_access::invoke(context, input).await,
        "ListManagedWorkgroups" | "list_managed_workgroups" => op_list_managed_workgroups::invoke(context, input).await,
        "ListNamespaces" | "list_namespaces" => op_list_namespaces::invoke(context, input).await,
        "ListRecoveryPoints" | "list_recovery_points" => op_list_recovery_points::invoke(context, input).await,
        "ListReservations" | "list_reservations" => op_list_reservations::invoke(context, input).await,
        "ListScheduledActions" | "list_scheduled_actions" => op_list_scheduled_actions::invoke(context, input).await,
        "ListSnapshotCopyConfigurations" | "list_snapshot_copy_configurations" => op_list_snapshot_copy_configurations::invoke(context, input).await,
        "ListSnapshots" | "list_snapshots" => op_list_snapshots::invoke(context, input).await,
        "ListTableRestoreStatus" | "list_table_restore_status" => op_list_table_restore_status::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListUsageLimits" | "list_usage_limits" => op_list_usage_limits::invoke(context, input).await,
        "ListWorkgroups" | "list_workgroups" => op_list_workgroups::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "redshift-serverless"))),
    }
}
