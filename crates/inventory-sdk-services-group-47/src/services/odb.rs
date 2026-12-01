use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "odb/op_list_autonomous_databases.rs"]
mod op_list_autonomous_databases;
#[path = "odb/op_list_cloud_autonomous_vm_clusters.rs"]
mod op_list_cloud_autonomous_vm_clusters;
#[path = "odb/op_list_cloud_exadata_infrastructures.rs"]
mod op_list_cloud_exadata_infrastructures;
#[path = "odb/op_list_cloud_vm_clusters.rs"]
mod op_list_cloud_vm_clusters;
#[path = "odb/op_list_exadb_vm_clusters.rs"]
mod op_list_exadb_vm_clusters;
#[path = "odb/op_list_exascale_db_storage_vaults.rs"]
mod op_list_exascale_db_storage_vaults;
#[path = "odb/op_list_odb_networks.rs"]
mod op_list_odb_networks;
#[path = "odb/op_list_odb_peering_connections.rs"]
mod op_list_odb_peering_connections;

fn client(context: &Context) -> Result<aws_sdk_odb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_odb::Client>("aws_sdk_odb", context.max_body_bytes(), || {
        let config = aws_sdk_odb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_odb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListAutonomousDatabases" | "list_autonomous_databases" => true,
        "ListCloudAutonomousVmClusters" | "list_cloud_autonomous_vm_clusters" => true,
        "ListCloudExadataInfrastructures" | "list_cloud_exadata_infrastructures" => true,
        "ListCloudVmClusters" | "list_cloud_vm_clusters" => true,
        "ListExadbVmClusters" | "list_exadb_vm_clusters" => true,
        "ListExascaleDbStorageVaults" | "list_exascale_db_storage_vaults" => true,
        "ListOdbNetworks" | "list_odb_networks" => true,
        "ListOdbPeeringConnections" | "list_odb_peering_connections" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAutonomousDatabases" | "list_autonomous_databases" => op_list_autonomous_databases::invoke(context, input).await,
        "ListCloudAutonomousVmClusters" | "list_cloud_autonomous_vm_clusters" => op_list_cloud_autonomous_vm_clusters::invoke(context, input).await,
        "ListCloudExadataInfrastructures" | "list_cloud_exadata_infrastructures" => op_list_cloud_exadata_infrastructures::invoke(context, input).await,
        "ListCloudVmClusters" | "list_cloud_vm_clusters" => op_list_cloud_vm_clusters::invoke(context, input).await,
        "ListExadbVmClusters" | "list_exadb_vm_clusters" => op_list_exadb_vm_clusters::invoke(context, input).await,
        "ListExascaleDbStorageVaults" | "list_exascale_db_storage_vaults" => op_list_exascale_db_storage_vaults::invoke(context, input).await,
        "ListOdbNetworks" | "list_odb_networks" => op_list_odb_networks::invoke(context, input).await,
        "ListOdbPeeringConnections" | "list_odb_peering_connections" => op_list_odb_peering_connections::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "odb"))),
    }
}
