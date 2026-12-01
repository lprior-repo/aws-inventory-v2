use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeAutoScalingConfiguration" | "describe_auto_scaling_configuration" => true,
        "DescribeObservabilityConfiguration" | "describe_observability_configuration" => true,
        "DescribeService" | "describe_service" => true,
        "DescribeVpcConnector" | "describe_vpc_connector" => true,
        "DescribeVpcIngressConnection" | "describe_vpc_ingress_connection" => true,
        "ListAutoScalingConfigurations" | "list_auto_scaling_configurations" => true,
        "ListConnections" | "list_connections" => true,
        "ListObservabilityConfigurations" | "list_observability_configurations" => true,
        "ListServices" | "list_services" => true,
        "ListVpcConnectors" | "list_vpc_connectors" => true,
        "ListVpcIngressConnections" | "list_vpc_ingress_connections" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAutoScalingConfiguration" | "describe_auto_scaling_configuration" => op_describe_auto_scaling_configuration::invoke(context, input).await,
        "DescribeObservabilityConfiguration" | "describe_observability_configuration" => op_describe_observability_configuration::invoke(context, input).await,
        "DescribeService" | "describe_service" => op_describe_service::invoke(context, input).await,
        "DescribeVpcConnector" | "describe_vpc_connector" => op_describe_vpc_connector::invoke(context, input).await,
        "DescribeVpcIngressConnection" | "describe_vpc_ingress_connection" => op_describe_vpc_ingress_connection::invoke(context, input).await,
        "ListAutoScalingConfigurations" | "list_auto_scaling_configurations" => op_list_auto_scaling_configurations::invoke(context, input).await,
        "ListConnections" | "list_connections" => op_list_connections::invoke(context, input).await,
        "ListObservabilityConfigurations" | "list_observability_configurations" => op_list_observability_configurations::invoke(context, input).await,
        "ListServices" | "list_services" => op_list_services::invoke(context, input).await,
        "ListVpcConnectors" | "list_vpc_connectors" => op_list_vpc_connectors::invoke(context, input).await,
        "ListVpcIngressConnections" | "list_vpc_ingress_connections" => op_list_vpc_ingress_connections::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apprunner"))),
    }
}
