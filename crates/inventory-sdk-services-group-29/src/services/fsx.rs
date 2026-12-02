use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "fsx/op_describe_backups.rs"]
mod op_describe_backups;
#[path = "fsx/op_describe_cluster_peers.rs"]
mod op_describe_cluster_peers;
#[path = "fsx/op_describe_data_repository_associations.rs"]
mod op_describe_data_repository_associations;
#[path = "fsx/op_describe_data_repository_tasks.rs"]
mod op_describe_data_repository_tasks;
#[path = "fsx/op_describe_file_caches.rs"]
mod op_describe_file_caches;
#[path = "fsx/op_describe_file_systems.rs"]
mod op_describe_file_systems;
#[path = "fsx/op_describe_s3_access_point_attachments.rs"]
mod op_describe_s3_access_point_attachments;
#[path = "fsx/op_describe_snapmirror_policies.rs"]
mod op_describe_snapmirror_policies;
#[path = "fsx/op_describe_snapmirror_relationships.rs"]
mod op_describe_snapmirror_relationships;
#[path = "fsx/op_describe_snapshot_policies.rs"]
mod op_describe_snapshot_policies;
#[path = "fsx/op_describe_snapshots.rs"]
mod op_describe_snapshots;
#[path = "fsx/op_describe_storage_virtual_machine_peers.rs"]
mod op_describe_storage_virtual_machine_peers;
#[path = "fsx/op_describe_storage_virtual_machines.rs"]
mod op_describe_storage_virtual_machines;
#[path = "fsx/op_describe_volumes.rs"]
mod op_describe_volumes;

fn client(context: &Context) -> Result<aws_sdk_fsx::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_fsx::Client>("aws_sdk_fsx", context.max_body_bytes(), || {
        let config = aws_sdk_fsx::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_fsx::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeBackups" | "describe_backups" | "DescribeClusterPeers" | "describe_cluster_peers" | "DescribeDataRepositoryAssociations" | "describe_data_repository_associations" | "DescribeDataRepositoryTasks" | "describe_data_repository_tasks" | "DescribeFileCaches" | "describe_file_caches" | "DescribeFileSystems" | "describe_file_systems" | "DescribeS3AccessPointAttachments" | "describe_s3_access_point_attachments" | "DescribeSnapmirrorPolicies" | "describe_snapmirror_policies" | "DescribeSnapmirrorRelationships" | "describe_snapmirror_relationships" | "DescribeSnapshotPolicies" | "describe_snapshot_policies" | "DescribeSnapshots" | "describe_snapshots" | "DescribeStorageVirtualMachinePeers" | "describe_storage_virtual_machine_peers" | "DescribeStorageVirtualMachines" | "describe_storage_virtual_machines" | "DescribeVolumes" | "describe_volumes")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeBackups" | "describe_backups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_backups::invoke(context, input)); future.await }
        "DescribeClusterPeers" | "describe_cluster_peers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cluster_peers::invoke(context, input)); future.await }
        "DescribeDataRepositoryAssociations" | "describe_data_repository_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_data_repository_associations::invoke(context, input)); future.await }
        "DescribeDataRepositoryTasks" | "describe_data_repository_tasks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_data_repository_tasks::invoke(context, input)); future.await }
        "DescribeFileCaches" | "describe_file_caches" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_file_caches::invoke(context, input)); future.await }
        "DescribeFileSystems" | "describe_file_systems" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_file_systems::invoke(context, input)); future.await }
        "DescribeS3AccessPointAttachments" | "describe_s3_access_point_attachments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_s3_access_point_attachments::invoke(context, input)); future.await }
        "DescribeSnapmirrorPolicies" | "describe_snapmirror_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapmirror_policies::invoke(context, input)); future.await }
        "DescribeSnapmirrorRelationships" | "describe_snapmirror_relationships" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapmirror_relationships::invoke(context, input)); future.await }
        "DescribeSnapshotPolicies" | "describe_snapshot_policies" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshot_policies::invoke(context, input)); future.await }
        "DescribeSnapshots" | "describe_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshots::invoke(context, input)); future.await }
        "DescribeStorageVirtualMachinePeers" | "describe_storage_virtual_machine_peers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_storage_virtual_machine_peers::invoke(context, input)); future.await }
        "DescribeStorageVirtualMachines" | "describe_storage_virtual_machines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_storage_virtual_machines::invoke(context, input)); future.await }
        "DescribeVolumes" | "describe_volumes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_volumes::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "fsx"))),
    }
}
