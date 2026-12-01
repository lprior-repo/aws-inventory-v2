mod services {
pub(crate) mod comprehendmedical;
pub(crate) mod compute_optimizer;
pub(crate) mod compute_optimizer_automation;
pub(crate) mod config_service;
pub(crate) mod connect;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"comprehendmedical" => services::comprehendmedical::supports(operation),
"compute-optimizer" => services::compute_optimizer::supports(operation),
"compute-optimizer-automation" => services::compute_optimizer_automation::supports(operation),
"config-service" => services::config_service::supports(operation),
"connect" => services::connect::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"comprehendmedical" => services::comprehendmedical::invoke(context, operation, input).await,
"compute-optimizer" => services::compute_optimizer::invoke(context, operation, input).await,
"compute-optimizer-automation" => services::compute_optimizer_automation::invoke(context, operation, input).await,
"config-service" => services::config_service::invoke(context, operation, input).await,
"connect" => services::connect::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
