use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetDbBackup" | "get_db_backup" => true,
        "GetDbCluster" | "get_db_cluster" => true,
        "GetDbInstance" | "get_db_instance" => true,
        "GetDbParameterGroup" | "get_db_parameter_group" => true,
        "ListDbBackups" | "list_db_backups" => true,
        "ListDbClusters" | "list_db_clusters" => true,
        "ListDbInstances" | "list_db_instances" => true,
        "ListDbInstancesForCluster" | "list_db_instances_for_cluster" => true,
        "ListDbParameterGroups" | "list_db_parameter_groups" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDbBackup" | "get_db_backup" => op_get_db_backup::invoke(context, input).await,
        "GetDbCluster" | "get_db_cluster" => op_get_db_cluster::invoke(context, input).await,
        "GetDbInstance" | "get_db_instance" => op_get_db_instance::invoke(context, input).await,
        "GetDbParameterGroup" | "get_db_parameter_group" => op_get_db_parameter_group::invoke(context, input).await,
        "ListDbBackups" | "list_db_backups" => op_list_db_backups::invoke(context, input).await,
        "ListDbClusters" | "list_db_clusters" => op_list_db_clusters::invoke(context, input).await,
        "ListDbInstances" | "list_db_instances" => op_list_db_instances::invoke(context, input).await,
        "ListDbInstancesForCluster" | "list_db_instances_for_cluster" => op_list_db_instances_for_cluster::invoke(context, input).await,
        "ListDbParameterGroups" | "list_db_parameter_groups" => op_list_db_parameter_groups::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "timestream-influxdb"))),
    }
}
