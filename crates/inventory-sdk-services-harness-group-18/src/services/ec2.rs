use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
mod op_allocate_address;
mod op_create_flow_logs;
mod op_create_internet_gateway;
mod op_create_key_pair;
mod op_create_launch_template;
mod op_create_route_table;
mod op_create_security_group;
mod op_create_snapshot;
mod op_create_subnet;
mod op_create_transit_gateway;
mod op_create_volume;
mod op_create_vpc;
mod op_create_vpc_endpoint;
mod op_describe_availability_zones;

fn client(context: &Context) -> Result<aws_sdk_ec2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ec2::Client>("aws_sdk_ec2", context.max_body_bytes(), || {
        let config = aws_sdk_ec2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ec2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "AllocateAddress" | "allocate_address" | "CreateFlowLogs" | "create_flow_logs" | "CreateInternetGateway" | "create_internet_gateway" | "CreateKeyPair" | "create_key_pair" | "CreateLaunchTemplate" | "create_launch_template" | "CreateRouteTable" | "create_route_table" | "CreateSecurityGroup" | "create_security_group" | "CreateSnapshot" | "create_snapshot" | "CreateSubnet" | "create_subnet" | "CreateTransitGateway" | "create_transit_gateway" | "CreateVolume" | "create_volume" | "CreateVpc" | "create_vpc" | "CreateVpcEndpoint" | "create_vpc_endpoint" | "DescribeAvailabilityZones" | "describe_availability_zones")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AllocateAddress" | "allocate_address" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_allocate_address::invoke(context, input)); future.await }
        "CreateFlowLogs" | "create_flow_logs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_flow_logs::invoke(context, input)); future.await }
        "CreateInternetGateway" | "create_internet_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_internet_gateway::invoke(context, input)); future.await }
        "CreateKeyPair" | "create_key_pair" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_key_pair::invoke(context, input)); future.await }
        "CreateLaunchTemplate" | "create_launch_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_launch_template::invoke(context, input)); future.await }
        "CreateRouteTable" | "create_route_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_route_table::invoke(context, input)); future.await }
        "CreateSecurityGroup" | "create_security_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_security_group::invoke(context, input)); future.await }
        "CreateSnapshot" | "create_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_snapshot::invoke(context, input)); future.await }
        "CreateSubnet" | "create_subnet" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_subnet::invoke(context, input)); future.await }
        "CreateTransitGateway" | "create_transit_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_transit_gateway::invoke(context, input)); future.await }
        "CreateVolume" | "create_volume" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_volume::invoke(context, input)); future.await }
        "CreateVpc" | "create_vpc" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_vpc::invoke(context, input)); future.await }
        "CreateVpcEndpoint" | "create_vpc_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_vpc_endpoint::invoke(context, input)); future.await }
        "DescribeAvailabilityZones" | "describe_availability_zones" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_availability_zones::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ec2"))),
    }
}
