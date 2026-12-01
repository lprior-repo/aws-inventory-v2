use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "evs/op_list_environment_connectors.rs"]
mod op_list_environment_connectors;
#[path = "evs/op_list_environment_hosts.rs"]
mod op_list_environment_hosts;
#[path = "evs/op_list_environment_vlans.rs"]
mod op_list_environment_vlans;
#[path = "evs/op_list_environments.rs"]
mod op_list_environments;
#[path = "evs/op_list_vm_entitlements.rs"]
mod op_list_vm_entitlements;

fn client(context: &Context) -> Result<aws_sdk_evs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_evs::Client>("aws_sdk_evs", context.max_body_bytes(), || {
        let config = aws_sdk_evs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_evs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListEnvironmentConnectors" | "list_environment_connectors" => true,
        "ListEnvironmentHosts" | "list_environment_hosts" => true,
        "ListEnvironmentVlans" | "list_environment_vlans" => true,
        "ListEnvironments" | "list_environments" => true,
        "ListVmEntitlements" | "list_vm_entitlements" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListEnvironmentConnectors" | "list_environment_connectors" => op_list_environment_connectors::invoke(context, input).await,
        "ListEnvironmentHosts" | "list_environment_hosts" => op_list_environment_hosts::invoke(context, input).await,
        "ListEnvironmentVlans" | "list_environment_vlans" => op_list_environment_vlans::invoke(context, input).await,
        "ListEnvironments" | "list_environments" => op_list_environments::invoke(context, input).await,
        "ListVmEntitlements" | "list_vm_entitlements" => op_list_vm_entitlements::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "evs"))),
    }
}
