use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_list_custom_domain_associations;
mod op_list_endpoint_access;
mod op_list_managed_workgroups;
mod op_list_namespaces;
mod op_list_recovery_points;
mod op_list_reservations;
mod op_list_scheduled_actions;
mod op_list_snapshot_copy_configurations;
mod op_list_snapshots;
mod op_list_table_restore_status;
mod op_list_tags_for_resource;
mod op_list_usage_limits;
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
    matches!(operation, "ListCustomDomainAssociations" | "list_custom_domain_associations" | "ListEndpointAccess" | "list_endpoint_access" | "ListManagedWorkgroups" | "list_managed_workgroups" | "ListNamespaces" | "list_namespaces" | "ListRecoveryPoints" | "list_recovery_points" | "ListReservations" | "list_reservations" | "ListScheduledActions" | "list_scheduled_actions" | "ListSnapshotCopyConfigurations" | "list_snapshot_copy_configurations" | "ListSnapshots" | "list_snapshots" | "ListTableRestoreStatus" | "list_table_restore_status" | "ListTagsForResource" | "list_tags_for_resource" | "ListUsageLimits" | "list_usage_limits" | "ListWorkgroups" | "list_workgroups")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCustomDomainAssociations" | "list_custom_domain_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_custom_domain_associations::invoke(context, input)); future.await }
        "ListEndpointAccess" | "list_endpoint_access" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_endpoint_access::invoke(context, input)); future.await }
        "ListManagedWorkgroups" | "list_managed_workgroups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_managed_workgroups::invoke(context, input)); future.await }
        "ListNamespaces" | "list_namespaces" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_namespaces::invoke(context, input)); future.await }
        "ListRecoveryPoints" | "list_recovery_points" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recovery_points::invoke(context, input)); future.await }
        "ListReservations" | "list_reservations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_reservations::invoke(context, input)); future.await }
        "ListScheduledActions" | "list_scheduled_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scheduled_actions::invoke(context, input)); future.await }
        "ListSnapshotCopyConfigurations" | "list_snapshot_copy_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_snapshot_copy_configurations::invoke(context, input)); future.await }
        "ListSnapshots" | "list_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_snapshots::invoke(context, input)); future.await }
        "ListTableRestoreStatus" | "list_table_restore_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_table_restore_status::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListUsageLimits" | "list_usage_limits" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_usage_limits::invoke(context, input)); future.await }
        "ListWorkgroups" | "list_workgroups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_workgroups::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "redshift-serverless"))),
    }
}
