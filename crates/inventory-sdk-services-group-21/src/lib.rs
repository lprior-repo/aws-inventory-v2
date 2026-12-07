mod services {
pub(crate) mod device_farm;
pub(crate) mod devops_agent;
pub(crate) mod devops_guru;
pub(crate) mod direct_connect;
pub(crate) mod directory_service;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"device-farm" => services::device_farm::supports(operation),
"devops-agent" => services::devops_agent::supports(operation),
"devops-guru" => services::devops_guru::supports(operation),
"direct-connect" => services::direct_connect::supports(operation),
"directory-service" => services::directory_service::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"device-farm" => services::device_farm::invoke(context, operation, input).await,
"devops-agent" => services::devops_agent::invoke(context, operation, input).await,
"devops-guru" => services::devops_guru::invoke(context, operation, input).await,
"direct-connect" => services::direct_connect::invoke(context, operation, input).await,
"directory-service" => services::directory_service::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
