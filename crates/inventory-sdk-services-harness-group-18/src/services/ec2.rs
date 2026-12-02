use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ec2/op_allocate_address.rs"]
mod op_allocate_address;
#[path = "ec2/op_create_flow_logs.rs"]
mod op_create_flow_logs;
#[path = "ec2/op_create_internet_gateway.rs"]
mod op_create_internet_gateway;
#[path = "ec2/op_create_key_pair.rs"]
mod op_create_key_pair;
#[path = "ec2/op_create_launch_template.rs"]
mod op_create_launch_template;
#[path = "ec2/op_create_security_group.rs"]
mod op_create_security_group;
#[path = "ec2/op_create_snapshot.rs"]
mod op_create_snapshot;
#[path = "ec2/op_create_subnet.rs"]
mod op_create_subnet;
#[path = "ec2/op_create_transit_gateway.rs"]
mod op_create_transit_gateway;
#[path = "ec2/op_create_volume.rs"]
mod op_create_volume;
#[path = "ec2/op_create_vpc.rs"]
mod op_create_vpc;
#[path = "ec2/op_create_vpc_endpoint.rs"]
mod op_create_vpc_endpoint;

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
    matches!(operation, "AllocateAddress" | "allocate_address" | "CreateFlowLogs" | "create_flow_logs" | "CreateInternetGateway" | "create_internet_gateway" | "CreateKeyPair" | "create_key_pair" | "CreateLaunchTemplate" | "create_launch_template" | "CreateSecurityGroup" | "create_security_group" | "CreateSnapshot" | "create_snapshot" | "CreateSubnet" | "create_subnet" | "CreateTransitGateway" | "create_transit_gateway" | "CreateVolume" | "create_volume" | "CreateVpc" | "create_vpc" | "CreateVpcEndpoint" | "create_vpc_endpoint")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AllocateAddress" | "allocate_address" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_allocate_address::invoke(context, input)); future.await }
        "CreateFlowLogs" | "create_flow_logs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_flow_logs::invoke(context, input)); future.await }
        "CreateInternetGateway" | "create_internet_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_internet_gateway::invoke(context, input)); future.await }
        "CreateKeyPair" | "create_key_pair" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_key_pair::invoke(context, input)); future.await }
        "CreateLaunchTemplate" | "create_launch_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_launch_template::invoke(context, input)); future.await }
        "CreateSecurityGroup" | "create_security_group" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_security_group::invoke(context, input)); future.await }
        "CreateSnapshot" | "create_snapshot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_snapshot::invoke(context, input)); future.await }
        "CreateSubnet" | "create_subnet" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_subnet::invoke(context, input)); future.await }
        "CreateTransitGateway" | "create_transit_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_transit_gateway::invoke(context, input)); future.await }
        "CreateVolume" | "create_volume" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_volume::invoke(context, input)); future.await }
        "CreateVpc" | "create_vpc" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_vpc::invoke(context, input)); future.await }
        "CreateVpcEndpoint" | "create_vpc_endpoint" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_vpc_endpoint::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ec2"))),
    }
}
