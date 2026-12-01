mod services {
pub(crate) mod mwaa_serverless;
pub(crate) mod neptune;
pub(crate) mod neptune_graph;
pub(crate) mod network_firewall;
pub(crate) mod network_security_manager;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"mwaa-serverless" => services::mwaa_serverless::supports(operation),
"neptune" => services::neptune::supports(operation),
"neptune-graph" => services::neptune_graph::supports(operation),
"network-firewall" => services::network_firewall::supports(operation),
"network-security-manager" => services::network_security_manager::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"mwaa-serverless" => services::mwaa_serverless::invoke(context, operation, input).await,
"neptune" => services::neptune::invoke(context, operation, input).await,
"neptune-graph" => services::neptune_graph::invoke(context, operation, input).await,
"network-firewall" => services::network_firewall::invoke(context, operation, input).await,
"network-security-manager" => services::network_security_manager::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
