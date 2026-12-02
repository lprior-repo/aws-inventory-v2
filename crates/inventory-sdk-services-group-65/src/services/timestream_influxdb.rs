use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "timestream_influxdb/op_get_db_backup.rs"]
mod op_get_db_backup;
#[path = "timestream_influxdb/op_get_db_cluster.rs"]
mod op_get_db_cluster;
#[path = "timestream_influxdb/op_get_db_instance.rs"]
mod op_get_db_instance;
#[path = "timestream_influxdb/op_get_db_parameter_group.rs"]
mod op_get_db_parameter_group;
#[path = "timestream_influxdb/op_list_db_backups.rs"]
mod op_list_db_backups;
#[path = "timestream_influxdb/op_list_db_clusters.rs"]
mod op_list_db_clusters;
#[path = "timestream_influxdb/op_list_db_instances.rs"]
mod op_list_db_instances;
#[path = "timestream_influxdb/op_list_db_instances_for_cluster.rs"]
mod op_list_db_instances_for_cluster;
#[path = "timestream_influxdb/op_list_db_parameter_groups.rs"]
mod op_list_db_parameter_groups;
#[path = "timestream_influxdb/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_timestreaminfluxdb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_timestreaminfluxdb::Client>("aws_sdk_timestreaminfluxdb", context.max_body_bytes(), || {
        let config = aws_sdk_timestreaminfluxdb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_timestreaminfluxdb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetDbBackup" | "get_db_backup" | "GetDbCluster" | "get_db_cluster" | "GetDbInstance" | "get_db_instance" | "GetDbParameterGroup" | "get_db_parameter_group" | "ListDbBackups" | "list_db_backups" | "ListDbClusters" | "list_db_clusters" | "ListDbInstances" | "list_db_instances" | "ListDbInstancesForCluster" | "list_db_instances_for_cluster" | "ListDbParameterGroups" | "list_db_parameter_groups" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDbBackup" | "get_db_backup" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_db_backup::invoke(context, input)); future.await }
        "GetDbCluster" | "get_db_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_db_cluster::invoke(context, input)); future.await }
        "GetDbInstance" | "get_db_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_db_instance::invoke(context, input)); future.await }
        "GetDbParameterGroup" | "get_db_parameter_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_db_parameter_group::invoke(context, input)); future.await }
        "ListDbBackups" | "list_db_backups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_db_backups::invoke(context, input)); future.await }
        "ListDbClusters" | "list_db_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_db_clusters::invoke(context, input)); future.await }
        "ListDbInstances" | "list_db_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_db_instances::invoke(context, input)); future.await }
        "ListDbInstancesForCluster" | "list_db_instances_for_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_db_instances_for_cluster::invoke(context, input)); future.await }
        "ListDbParameterGroups" | "list_db_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_db_parameter_groups::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "timestream-influxdb"))),
    }
}
