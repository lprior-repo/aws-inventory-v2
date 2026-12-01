use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "redshift/op_describe_cluster_db_revisions.rs"]
mod op_describe_cluster_db_revisions;
#[path = "redshift/op_describe_cluster_parameter_groups.rs"]
mod op_describe_cluster_parameter_groups;
#[path = "redshift/op_describe_cluster_security_groups.rs"]
mod op_describe_cluster_security_groups;
#[path = "redshift/op_describe_cluster_snapshots.rs"]
mod op_describe_cluster_snapshots;
#[path = "redshift/op_describe_cluster_subnet_groups.rs"]
mod op_describe_cluster_subnet_groups;
#[path = "redshift/op_describe_data_shares_for_producer.rs"]
mod op_describe_data_shares_for_producer;
#[path = "redshift/op_describe_endpoint_access.rs"]
mod op_describe_endpoint_access;
#[path = "redshift/op_describe_endpoint_authorization.rs"]
mod op_describe_endpoint_authorization;
#[path = "redshift/op_describe_event_subscriptions.rs"]
mod op_describe_event_subscriptions;
#[path = "redshift/op_describe_hsm_client_certificates.rs"]
mod op_describe_hsm_client_certificates;
#[path = "redshift/op_describe_hsm_configurations.rs"]
mod op_describe_hsm_configurations;
#[path = "redshift/op_describe_inbound_integrations.rs"]
mod op_describe_inbound_integrations;
#[path = "redshift/op_describe_integrations.rs"]
mod op_describe_integrations;
#[path = "redshift/op_describe_qev2_idc_applications.rs"]
mod op_describe_qev2_idc_applications;
#[path = "redshift/op_describe_redshift_idc_applications.rs"]
mod op_describe_redshift_idc_applications;
#[path = "redshift/op_describe_reserved_node_exchange_status.rs"]
mod op_describe_reserved_node_exchange_status;
#[path = "redshift/op_describe_reserved_nodes.rs"]
mod op_describe_reserved_nodes;
#[path = "redshift/op_describe_scheduled_actions.rs"]
mod op_describe_scheduled_actions;
#[path = "redshift/op_describe_snapshot_copy_grants.rs"]
mod op_describe_snapshot_copy_grants;
#[path = "redshift/op_describe_snapshot_schedules.rs"]
mod op_describe_snapshot_schedules;
#[path = "redshift/op_describe_usage_limits.rs"]
mod op_describe_usage_limits;
#[path = "redshift/op_list_recommendations.rs"]
mod op_list_recommendations;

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
        "DescribeClusterDbRevisions" | "describe_cluster_db_revisions" => true,
        "DescribeClusterParameterGroups" | "describe_cluster_parameter_groups" => true,
        "DescribeClusterSecurityGroups" | "describe_cluster_security_groups" => true,
        "DescribeClusterSnapshots" | "describe_cluster_snapshots" => true,
        "DescribeClusterSubnetGroups" | "describe_cluster_subnet_groups" => true,
        "DescribeDataSharesForProducer" | "describe_data_shares_for_producer" => true,
        "DescribeEndpointAccess" | "describe_endpoint_access" => true,
        "DescribeEndpointAuthorization" | "describe_endpoint_authorization" => true,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => true,
        "DescribeHsmClientCertificates" | "describe_hsm_client_certificates" => true,
        "DescribeHsmConfigurations" | "describe_hsm_configurations" => true,
        "DescribeInboundIntegrations" | "describe_inbound_integrations" => true,
        "DescribeIntegrations" | "describe_integrations" => true,
        "DescribeQev2IdcApplications" | "describe_qev2_idc_applications" => true,
        "DescribeRedshiftIdcApplications" | "describe_redshift_idc_applications" => true,
        "DescribeReservedNodeExchangeStatus" | "describe_reserved_node_exchange_status" => true,
        "DescribeReservedNodes" | "describe_reserved_nodes" => true,
        "DescribeScheduledActions" | "describe_scheduled_actions" => true,
        "DescribeSnapshotCopyGrants" | "describe_snapshot_copy_grants" => true,
        "DescribeSnapshotSchedules" | "describe_snapshot_schedules" => true,
        "DescribeUsageLimits" | "describe_usage_limits" => true,
        "ListRecommendations" | "list_recommendations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeClusterDbRevisions" | "describe_cluster_db_revisions" => op_describe_cluster_db_revisions::invoke(context, input).await,
        "DescribeClusterParameterGroups" | "describe_cluster_parameter_groups" => op_describe_cluster_parameter_groups::invoke(context, input).await,
        "DescribeClusterSecurityGroups" | "describe_cluster_security_groups" => op_describe_cluster_security_groups::invoke(context, input).await,
        "DescribeClusterSnapshots" | "describe_cluster_snapshots" => op_describe_cluster_snapshots::invoke(context, input).await,
        "DescribeClusterSubnetGroups" | "describe_cluster_subnet_groups" => op_describe_cluster_subnet_groups::invoke(context, input).await,
        "DescribeDataSharesForProducer" | "describe_data_shares_for_producer" => op_describe_data_shares_for_producer::invoke(context, input).await,
        "DescribeEndpointAccess" | "describe_endpoint_access" => op_describe_endpoint_access::invoke(context, input).await,
        "DescribeEndpointAuthorization" | "describe_endpoint_authorization" => op_describe_endpoint_authorization::invoke(context, input).await,
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => op_describe_event_subscriptions::invoke(context, input).await,
        "DescribeHsmClientCertificates" | "describe_hsm_client_certificates" => op_describe_hsm_client_certificates::invoke(context, input).await,
        "DescribeHsmConfigurations" | "describe_hsm_configurations" => op_describe_hsm_configurations::invoke(context, input).await,
        "DescribeInboundIntegrations" | "describe_inbound_integrations" => op_describe_inbound_integrations::invoke(context, input).await,
        "DescribeIntegrations" | "describe_integrations" => op_describe_integrations::invoke(context, input).await,
        "DescribeQev2IdcApplications" | "describe_qev2_idc_applications" => op_describe_qev2_idc_applications::invoke(context, input).await,
        "DescribeRedshiftIdcApplications" | "describe_redshift_idc_applications" => op_describe_redshift_idc_applications::invoke(context, input).await,
        "DescribeReservedNodeExchangeStatus" | "describe_reserved_node_exchange_status" => op_describe_reserved_node_exchange_status::invoke(context, input).await,
        "DescribeReservedNodes" | "describe_reserved_nodes" => op_describe_reserved_nodes::invoke(context, input).await,
        "DescribeScheduledActions" | "describe_scheduled_actions" => op_describe_scheduled_actions::invoke(context, input).await,
        "DescribeSnapshotCopyGrants" | "describe_snapshot_copy_grants" => op_describe_snapshot_copy_grants::invoke(context, input).await,
        "DescribeSnapshotSchedules" | "describe_snapshot_schedules" => op_describe_snapshot_schedules::invoke(context, input).await,
        "DescribeUsageLimits" | "describe_usage_limits" => op_describe_usage_limits::invoke(context, input).await,
        "ListRecommendations" | "list_recommendations" => op_list_recommendations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "redshift"))),
    }
}
