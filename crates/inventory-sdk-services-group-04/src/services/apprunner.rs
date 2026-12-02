use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "apprunner/op_describe_auto_scaling_configuration.rs"]
mod op_describe_auto_scaling_configuration;
#[path = "apprunner/op_describe_observability_configuration.rs"]
mod op_describe_observability_configuration;
#[path = "apprunner/op_describe_service.rs"]
mod op_describe_service;
#[path = "apprunner/op_describe_vpc_connector.rs"]
mod op_describe_vpc_connector;
#[path = "apprunner/op_describe_vpc_ingress_connection.rs"]
mod op_describe_vpc_ingress_connection;
#[path = "apprunner/op_list_auto_scaling_configurations.rs"]
mod op_list_auto_scaling_configurations;
#[path = "apprunner/op_list_connections.rs"]
mod op_list_connections;
#[path = "apprunner/op_list_observability_configurations.rs"]
mod op_list_observability_configurations;
#[path = "apprunner/op_list_services.rs"]
mod op_list_services;
#[path = "apprunner/op_list_vpc_connectors.rs"]
mod op_list_vpc_connectors;
#[path = "apprunner/op_list_vpc_ingress_connections.rs"]
mod op_list_vpc_ingress_connections;

fn client(context: &Context) -> Result<aws_sdk_apprunner::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_apprunner::Client>("aws_sdk_apprunner", context.max_body_bytes(), || {
        let config = aws_sdk_apprunner::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_apprunner::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAutoScalingConfiguration" | "describe_auto_scaling_configuration" | "DescribeObservabilityConfiguration" | "describe_observability_configuration" | "DescribeService" | "describe_service" | "DescribeVpcConnector" | "describe_vpc_connector" | "DescribeVpcIngressConnection" | "describe_vpc_ingress_connection" | "ListAutoScalingConfigurations" | "list_auto_scaling_configurations" | "ListConnections" | "list_connections" | "ListObservabilityConfigurations" | "list_observability_configurations" | "ListServices" | "list_services" | "ListVpcConnectors" | "list_vpc_connectors" | "ListVpcIngressConnections" | "list_vpc_ingress_connections")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAutoScalingConfiguration" | "describe_auto_scaling_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_auto_scaling_configuration::invoke(context, input)); future.await }
        "DescribeObservabilityConfiguration" | "describe_observability_configuration" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_observability_configuration::invoke(context, input)); future.await }
        "DescribeService" | "describe_service" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_service::invoke(context, input)); future.await }
        "DescribeVpcConnector" | "describe_vpc_connector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_connector::invoke(context, input)); future.await }
        "DescribeVpcIngressConnection" | "describe_vpc_ingress_connection" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_vpc_ingress_connection::invoke(context, input)); future.await }
        "ListAutoScalingConfigurations" | "list_auto_scaling_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_auto_scaling_configurations::invoke(context, input)); future.await }
        "ListConnections" | "list_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connections::invoke(context, input)); future.await }
        "ListObservabilityConfigurations" | "list_observability_configurations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_observability_configurations::invoke(context, input)); future.await }
        "ListServices" | "list_services" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_services::invoke(context, input)); future.await }
        "ListVpcConnectors" | "list_vpc_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpc_connectors::invoke(context, input)); future.await }
        "ListVpcIngressConnections" | "list_vpc_ingress_connections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_vpc_ingress_connections::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apprunner"))),
    }
}
