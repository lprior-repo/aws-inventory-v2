use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "redshift/op_create_cluster.rs"]
mod op_create_cluster;
#[path = "redshift/op_create_cluster_snapshot.rs"]
mod op_create_cluster_snapshot;
#[path = "redshift/op_create_cluster_subnet_group.rs"]
mod op_create_cluster_subnet_group;
#[path = "redshift/op_create_endpoint_access.rs"]
mod op_create_endpoint_access;
#[path = "redshift/op_create_event_subscription.rs"]
mod op_create_event_subscription;
#[path = "redshift/op_create_hsm_client_certificate.rs"]
mod op_create_hsm_client_certificate;
#[path = "redshift/op_create_hsm_configuration.rs"]
mod op_create_hsm_configuration;
#[path = "redshift/op_create_integration.rs"]
mod op_create_integration;
#[path = "redshift/op_create_qev2_idc_application.rs"]
mod op_create_qev2_idc_application;
#[path = "redshift/op_create_redshift_idc_application.rs"]
mod op_create_redshift_idc_application;
#[path = "redshift/op_create_scheduled_action.rs"]
mod op_create_scheduled_action;
#[path = "redshift/op_create_snapshot_copy_grant.rs"]
mod op_create_snapshot_copy_grant;
#[path = "redshift/op_create_snapshot_schedule.rs"]
mod op_create_snapshot_schedule;
#[path = "redshift/op_create_usage_limit.rs"]
mod op_create_usage_limit;

fn client(context: &Context) -> Result<aws_sdk_redshift::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_redshift::Client>("aws_sdk_redshift", context.max_body_bytes(), || {
        let config = aws_sdk_redshift::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_redshift::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCluster" | "create_cluster" | "CreateClusterSnapshot" | "create_cluster_snapshot" | "CreateClusterSubnetGroup" | "create_cluster_subnet_group" | "CreateEndpointAccess" | "create_endpoint_access" | "CreateEventSubscription" | "create_event_subscription" | "CreateHsmClientCertificate" | "create_hsm_client_certificate" | "CreateHsmConfiguration" | "create_hsm_configuration" | "CreateIntegration" | "create_integration" | "CreateQev2IdcApplication" | "create_qev2_idc_application" | "CreateRedshiftIdcApplication" | "create_redshift_idc_application" | "CreateScheduledAction" | "create_scheduled_action" | "CreateSnapshotCopyGrant" | "create_snapshot_copy_grant" | "CreateSnapshotSchedule" | "create_snapshot_schedule" | "CreateUsageLimit" | "create_usage_limit")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCluster" | "create_cluster" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster::invoke(context, input)); future.await }
        "CreateClusterSnapshot" | "create_cluster_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster_snapshot::invoke(context, input)); future.await }
        "CreateClusterSubnetGroup" | "create_cluster_subnet_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_cluster_subnet_group::invoke(context, input)); future.await }
        "CreateEndpointAccess" | "create_endpoint_access" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_endpoint_access::invoke(context, input)); future.await }
        "CreateEventSubscription" | "create_event_subscription" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_event_subscription::invoke(context, input)); future.await }
        "CreateHsmClientCertificate" | "create_hsm_client_certificate" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_hsm_client_certificate::invoke(context, input)); future.await }
        "CreateHsmConfiguration" | "create_hsm_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_hsm_configuration::invoke(context, input)); future.await }
        "CreateIntegration" | "create_integration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_integration::invoke(context, input)); future.await }
        "CreateQev2IdcApplication" | "create_qev2_idc_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_qev2_idc_application::invoke(context, input)); future.await }
        "CreateRedshiftIdcApplication" | "create_redshift_idc_application" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_redshift_idc_application::invoke(context, input)); future.await }
        "CreateScheduledAction" | "create_scheduled_action" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_scheduled_action::invoke(context, input)); future.await }
        "CreateSnapshotCopyGrant" | "create_snapshot_copy_grant" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_snapshot_copy_grant::invoke(context, input)); future.await }
        "CreateSnapshotSchedule" | "create_snapshot_schedule" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_snapshot_schedule::invoke(context, input)); future.await }
        "CreateUsageLimit" | "create_usage_limit" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_usage_limit::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "redshift"))),
    }
}
