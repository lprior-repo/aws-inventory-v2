use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "backup_gateway/op_get_gateway.rs"]
mod op_get_gateway;
#[path = "backup_gateway/op_get_hypervisor.rs"]
mod op_get_hypervisor;
#[path = "backup_gateway/op_get_virtual_machine.rs"]
mod op_get_virtual_machine;
#[path = "backup_gateway/op_list_gateways.rs"]
mod op_list_gateways;
#[path = "backup_gateway/op_list_hypervisors.rs"]
mod op_list_hypervisors;
#[path = "backup_gateway/op_list_virtual_machines.rs"]
mod op_list_virtual_machines;

fn client(context: &Context) -> Result<aws_sdk_backupgateway::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_backupgateway::Client>("aws_sdk_backupgateway", context.max_body_bytes(), || {
        let config = aws_sdk_backupgateway::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_backupgateway::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetGateway" | "get_gateway" => true,
        "GetHypervisor" | "get_hypervisor" => true,
        "GetVirtualMachine" | "get_virtual_machine" => true,
        "ListGateways" | "list_gateways" => true,
        "ListHypervisors" | "list_hypervisors" => true,
        "ListVirtualMachines" | "list_virtual_machines" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetGateway" | "get_gateway" => op_get_gateway::invoke(context, input).await,
        "GetHypervisor" | "get_hypervisor" => op_get_hypervisor::invoke(context, input).await,
        "GetVirtualMachine" | "get_virtual_machine" => op_get_virtual_machine::invoke(context, input).await,
        "ListGateways" | "list_gateways" => op_list_gateways::invoke(context, input).await,
        "ListHypervisors" | "list_hypervisors" => op_list_hypervisors::invoke(context, input).await,
        "ListVirtualMachines" | "list_virtual_machines" => op_list_virtual_machines::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup-gateway"))),
    }
}
