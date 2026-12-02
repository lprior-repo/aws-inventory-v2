use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "docdb_elastic/op_list_cluster_snapshots.rs"]
mod op_list_cluster_snapshots;
#[path = "docdb_elastic/op_list_clusters.rs"]
mod op_list_clusters;
#[path = "docdb_elastic/op_list_pending_maintenance_actions.rs"]
mod op_list_pending_maintenance_actions;

fn client(context: &Context) -> Result<aws_sdk_docdbelastic::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_docdbelastic::Client>("aws_sdk_docdbelastic", context.max_body_bytes(), || {
        let config = aws_sdk_docdbelastic::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_docdbelastic::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListClusterSnapshots" | "list_cluster_snapshots" | "ListClusters" | "list_clusters" | "ListPendingMaintenanceActions" | "list_pending_maintenance_actions")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListClusterSnapshots" | "list_cluster_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_cluster_snapshots::invoke(context, input)); future.await }
        "ListClusters" | "list_clusters" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_clusters::invoke(context, input)); future.await }
        "ListPendingMaintenanceActions" | "list_pending_maintenance_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_pending_maintenance_actions::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "docdb-elastic"))),
    }
}
