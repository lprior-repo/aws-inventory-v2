use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "AllocateAddress" | "allocate_address" => true,
        "CreateFlowLogs" | "create_flow_logs" => true,
        "CreateInternetGateway" | "create_internet_gateway" => true,
        "CreateKeyPair" | "create_key_pair" => true,
        "CreateLaunchTemplate" | "create_launch_template" => true,
        "CreateSecurityGroup" | "create_security_group" => true,
        "CreateSnapshot" | "create_snapshot" => true,
        "CreateSubnet" | "create_subnet" => true,
        "CreateTransitGateway" | "create_transit_gateway" => true,
        "CreateVolume" | "create_volume" => true,
        "CreateVpc" | "create_vpc" => true,
        "CreateVpcEndpoint" | "create_vpc_endpoint" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AllocateAddress" | "allocate_address" => op_allocate_address::invoke(context, input).await,
        "CreateFlowLogs" | "create_flow_logs" => op_create_flow_logs::invoke(context, input).await,
        "CreateInternetGateway" | "create_internet_gateway" => op_create_internet_gateway::invoke(context, input).await,
        "CreateKeyPair" | "create_key_pair" => op_create_key_pair::invoke(context, input).await,
        "CreateLaunchTemplate" | "create_launch_template" => op_create_launch_template::invoke(context, input).await,
        "CreateSecurityGroup" | "create_security_group" => op_create_security_group::invoke(context, input).await,
        "CreateSnapshot" | "create_snapshot" => op_create_snapshot::invoke(context, input).await,
        "CreateSubnet" | "create_subnet" => op_create_subnet::invoke(context, input).await,
        "CreateTransitGateway" | "create_transit_gateway" => op_create_transit_gateway::invoke(context, input).await,
        "CreateVolume" | "create_volume" => op_create_volume::invoke(context, input).await,
        "CreateVpc" | "create_vpc" => op_create_vpc::invoke(context, input).await,
        "CreateVpcEndpoint" | "create_vpc_endpoint" => op_create_vpc_endpoint::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ec2"))),
    }
}
