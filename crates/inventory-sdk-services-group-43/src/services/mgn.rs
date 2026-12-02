use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "mgn/op_describe_launch_configuration_templates.rs"]
mod op_describe_launch_configuration_templates;
#[path = "mgn/op_describe_replication_configuration_templates.rs"]
mod op_describe_replication_configuration_templates;
#[path = "mgn/op_describe_source_servers.rs"]
mod op_describe_source_servers;
#[path = "mgn/op_describe_vcenter_clients.rs"]
mod op_describe_vcenter_clients;
#[path = "mgn/op_list_applications.rs"]
mod op_list_applications;
#[path = "mgn/op_list_connectors.rs"]
mod op_list_connectors;
#[path = "mgn/op_list_waves.rs"]
mod op_list_waves;

fn client(context: &Context) -> Result<aws_sdk_mgn::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mgn::Client>("aws_sdk_mgn", context.max_body_bytes(), || {
        let config = aws_sdk_mgn::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mgn::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeLaunchConfigurationTemplates" | "describe_launch_configuration_templates" | "DescribeReplicationConfigurationTemplates" | "describe_replication_configuration_templates" | "DescribeSourceServers" | "describe_source_servers" | "DescribeVcenterClients" | "describe_vcenter_clients" | "ListApplications" | "list_applications" | "ListConnectors" | "list_connectors" | "ListWaves" | "list_waves")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeLaunchConfigurationTemplates" | "describe_launch_configuration_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_launch_configuration_templates::invoke(context, input)); future.await }
        "DescribeReplicationConfigurationTemplates" | "describe_replication_configuration_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_replication_configuration_templates::invoke(context, input)); future.await }
        "DescribeSourceServers" | "describe_source_servers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_source_servers::invoke(context, input)); future.await }
        "DescribeVcenterClients" | "describe_vcenter_clients" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vcenter_clients::invoke(context, input)); future.await }
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        "ListWaves" | "list_waves" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_waves::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mgn"))),
    }
}
