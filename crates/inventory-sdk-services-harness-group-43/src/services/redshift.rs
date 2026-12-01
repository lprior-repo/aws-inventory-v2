use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateCluster" | "create_cluster" => true,
        "CreateClusterSnapshot" | "create_cluster_snapshot" => true,
        "CreateClusterSubnetGroup" | "create_cluster_subnet_group" => true,
        "CreateEndpointAccess" | "create_endpoint_access" => true,
        "CreateEventSubscription" | "create_event_subscription" => true,
        "CreateHsmClientCertificate" | "create_hsm_client_certificate" => true,
        "CreateHsmConfiguration" | "create_hsm_configuration" => true,
        "CreateIntegration" | "create_integration" => true,
        "CreateQev2IdcApplication" | "create_qev2_idc_application" => true,
        "CreateRedshiftIdcApplication" | "create_redshift_idc_application" => true,
        "CreateScheduledAction" | "create_scheduled_action" => true,
        "CreateSnapshotCopyGrant" | "create_snapshot_copy_grant" => true,
        "CreateSnapshotSchedule" | "create_snapshot_schedule" => true,
        "CreateUsageLimit" | "create_usage_limit" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCluster" | "create_cluster" => op_create_cluster::invoke(context, input).await,
        "CreateClusterSnapshot" | "create_cluster_snapshot" => op_create_cluster_snapshot::invoke(context, input).await,
        "CreateClusterSubnetGroup" | "create_cluster_subnet_group" => op_create_cluster_subnet_group::invoke(context, input).await,
        "CreateEndpointAccess" | "create_endpoint_access" => op_create_endpoint_access::invoke(context, input).await,
        "CreateEventSubscription" | "create_event_subscription" => op_create_event_subscription::invoke(context, input).await,
        "CreateHsmClientCertificate" | "create_hsm_client_certificate" => op_create_hsm_client_certificate::invoke(context, input).await,
        "CreateHsmConfiguration" | "create_hsm_configuration" => op_create_hsm_configuration::invoke(context, input).await,
        "CreateIntegration" | "create_integration" => op_create_integration::invoke(context, input).await,
        "CreateQev2IdcApplication" | "create_qev2_idc_application" => op_create_qev2_idc_application::invoke(context, input).await,
        "CreateRedshiftIdcApplication" | "create_redshift_idc_application" => op_create_redshift_idc_application::invoke(context, input).await,
        "CreateScheduledAction" | "create_scheduled_action" => op_create_scheduled_action::invoke(context, input).await,
        "CreateSnapshotCopyGrant" | "create_snapshot_copy_grant" => op_create_snapshot_copy_grant::invoke(context, input).await,
        "CreateSnapshotSchedule" | "create_snapshot_schedule" => op_create_snapshot_schedule::invoke(context, input).await,
        "CreateUsageLimit" | "create_usage_limit" => op_create_usage_limit::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "redshift"))),
    }
}
