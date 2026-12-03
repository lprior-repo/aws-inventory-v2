mod services {
pub(crate) mod agent_registry_control;
pub(crate) mod aiops;
pub(crate) mod amp;
pub(crate) mod amplify;
pub(crate) mod amplifybackend;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"agent-registry-control" => services::agent_registry_control::supports(operation),
"aiops" => services::aiops::supports(operation),
"amp" => services::amp::supports(operation),
"amplify" => services::amplify::supports(operation),
"amplifybackend" => services::amplifybackend::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"agent-registry-control" => services::agent_registry_control::invoke(context, operation, input).await,
"aiops" => services::aiops::invoke(context, operation, input).await,
"amp" => services::amp::invoke(context, operation, input).await,
"amplify" => services::amplify::invoke(context, operation, input).await,
"amplifybackend" => services::amplifybackend::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
