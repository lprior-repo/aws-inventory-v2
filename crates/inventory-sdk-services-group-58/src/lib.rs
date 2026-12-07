mod services {
pub(crate) mod scheduler;
pub(crate) mod schemas;
pub(crate) mod secrets_manager;
pub(crate) mod security_ir;
pub(crate) mod securityagent;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"scheduler" => services::scheduler::supports(operation),
"schemas" => services::schemas::supports(operation),
"secrets-manager" => services::secrets_manager::supports(operation),
"security-ir" => services::security_ir::supports(operation),
"securityagent" => services::securityagent::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"scheduler" => services::scheduler::invoke(context, operation, input).await,
"schemas" => services::schemas::invoke(context, operation, input).await,
"secrets-manager" => services::secrets_manager::invoke(context, operation, input).await,
"security-ir" => services::security_ir::invoke(context, operation, input).await,
"securityagent" => services::securityagent::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
