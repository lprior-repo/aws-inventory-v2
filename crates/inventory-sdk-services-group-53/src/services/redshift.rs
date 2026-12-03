use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_describe_cluster_db_revisions;
mod op_describe_cluster_parameter_groups;
mod op_describe_cluster_security_groups;
mod op_describe_cluster_snapshots;
mod op_describe_cluster_subnet_groups;
mod op_describe_data_shares_for_producer;
mod op_describe_endpoint_access;
mod op_describe_endpoint_authorization;
mod op_describe_event_subscriptions;
mod op_describe_hsm_client_certificates;
mod op_describe_hsm_configurations;
mod op_describe_inbound_integrations;
mod op_describe_integrations;
mod op_describe_qev2_idc_applications;
mod op_describe_redshift_idc_applications;
mod op_describe_reserved_node_exchange_status;
mod op_describe_reserved_nodes;
mod op_describe_scheduled_actions;
mod op_describe_snapshot_copy_grants;
mod op_describe_snapshot_schedules;
mod op_describe_usage_limits;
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
    matches!(operation, "DescribeClusterDbRevisions" | "describe_cluster_db_revisions" | "DescribeClusterParameterGroups" | "describe_cluster_parameter_groups" | "DescribeClusterSecurityGroups" | "describe_cluster_security_groups" | "DescribeClusterSnapshots" | "describe_cluster_snapshots" | "DescribeClusterSubnetGroups" | "describe_cluster_subnet_groups" | "DescribeDataSharesForProducer" | "describe_data_shares_for_producer" | "DescribeEndpointAccess" | "describe_endpoint_access" | "DescribeEndpointAuthorization" | "describe_endpoint_authorization" | "DescribeEventSubscriptions" | "describe_event_subscriptions" | "DescribeHsmClientCertificates" | "describe_hsm_client_certificates" | "DescribeHsmConfigurations" | "describe_hsm_configurations" | "DescribeInboundIntegrations" | "describe_inbound_integrations" | "DescribeIntegrations" | "describe_integrations" | "DescribeQev2IdcApplications" | "describe_qev2_idc_applications" | "DescribeRedshiftIdcApplications" | "describe_redshift_idc_applications" | "DescribeReservedNodeExchangeStatus" | "describe_reserved_node_exchange_status" | "DescribeReservedNodes" | "describe_reserved_nodes" | "DescribeScheduledActions" | "describe_scheduled_actions" | "DescribeSnapshotCopyGrants" | "describe_snapshot_copy_grants" | "DescribeSnapshotSchedules" | "describe_snapshot_schedules" | "DescribeUsageLimits" | "describe_usage_limits" | "ListRecommendations" | "list_recommendations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeClusterDbRevisions" | "describe_cluster_db_revisions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cluster_db_revisions::invoke(context, input)); future.await }
        "DescribeClusterParameterGroups" | "describe_cluster_parameter_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cluster_parameter_groups::invoke(context, input)); future.await }
        "DescribeClusterSecurityGroups" | "describe_cluster_security_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cluster_security_groups::invoke(context, input)); future.await }
        "DescribeClusterSnapshots" | "describe_cluster_snapshots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cluster_snapshots::invoke(context, input)); future.await }
        "DescribeClusterSubnetGroups" | "describe_cluster_subnet_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_cluster_subnet_groups::invoke(context, input)); future.await }
        "DescribeDataSharesForProducer" | "describe_data_shares_for_producer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_data_shares_for_producer::invoke(context, input)); future.await }
        "DescribeEndpointAccess" | "describe_endpoint_access" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_endpoint_access::invoke(context, input)); future.await }
        "DescribeEndpointAuthorization" | "describe_endpoint_authorization" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_endpoint_authorization::invoke(context, input)); future.await }
        "DescribeEventSubscriptions" | "describe_event_subscriptions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_event_subscriptions::invoke(context, input)); future.await }
        "DescribeHsmClientCertificates" | "describe_hsm_client_certificates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_hsm_client_certificates::invoke(context, input)); future.await }
        "DescribeHsmConfigurations" | "describe_hsm_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_hsm_configurations::invoke(context, input)); future.await }
        "DescribeInboundIntegrations" | "describe_inbound_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_inbound_integrations::invoke(context, input)); future.await }
        "DescribeIntegrations" | "describe_integrations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_integrations::invoke(context, input)); future.await }
        "DescribeQev2IdcApplications" | "describe_qev2_idc_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_qev2_idc_applications::invoke(context, input)); future.await }
        "DescribeRedshiftIdcApplications" | "describe_redshift_idc_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_redshift_idc_applications::invoke(context, input)); future.await }
        "DescribeReservedNodeExchangeStatus" | "describe_reserved_node_exchange_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_node_exchange_status::invoke(context, input)); future.await }
        "DescribeReservedNodes" | "describe_reserved_nodes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_reserved_nodes::invoke(context, input)); future.await }
        "DescribeScheduledActions" | "describe_scheduled_actions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_scheduled_actions::invoke(context, input)); future.await }
        "DescribeSnapshotCopyGrants" | "describe_snapshot_copy_grants" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshot_copy_grants::invoke(context, input)); future.await }
        "DescribeSnapshotSchedules" | "describe_snapshot_schedules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_snapshot_schedules::invoke(context, input)); future.await }
        "DescribeUsageLimits" | "describe_usage_limits" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_usage_limits::invoke(context, input)); future.await }
        "ListRecommendations" | "list_recommendations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_recommendations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "redshift"))),
    }
}
