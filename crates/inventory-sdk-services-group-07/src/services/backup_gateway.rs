use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetGateway" | "get_gateway" | "GetHypervisor" | "get_hypervisor" | "GetVirtualMachine" | "get_virtual_machine" | "ListGateways" | "list_gateways" | "ListHypervisors" | "list_hypervisors" | "ListVirtualMachines" | "list_virtual_machines")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetGateway" | "get_gateway" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_gateway::invoke(context, input)); future.await }
        "GetHypervisor" | "get_hypervisor" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_hypervisor::invoke(context, input)); future.await }
        "GetVirtualMachine" | "get_virtual_machine" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_virtual_machine::invoke(context, input)); future.await }
        "ListGateways" | "list_gateways" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_gateways::invoke(context, input)); future.await }
        "ListHypervisors" | "list_hypervisors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_hypervisors::invoke(context, input)); future.await }
        "ListVirtualMachines" | "list_virtual_machines" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_virtual_machines::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backup-gateway"))),
    }
}
