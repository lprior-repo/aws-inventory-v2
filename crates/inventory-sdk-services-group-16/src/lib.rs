mod services {
pub(crate) mod cognito_sync;
pub(crate) mod comprehend;
pub(crate) mod comprehendmedical;
pub(crate) mod compute_optimizer;
pub(crate) mod compute_optimizer_automation;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cognito-sync" => services::cognito_sync::supports(operation),
"comprehend" => services::comprehend::supports(operation),
"comprehendmedical" => services::comprehendmedical::supports(operation),
"compute-optimizer" => services::compute_optimizer::supports(operation),
"compute-optimizer-automation" => services::compute_optimizer_automation::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cognito-sync" => services::cognito_sync::invoke(context, operation, input).await,
"comprehend" => services::comprehend::invoke(context, operation, input).await,
"comprehendmedical" => services::comprehendmedical::invoke(context, operation, input).await,
"compute-optimizer" => services::compute_optimizer::invoke(context, operation, input).await,
"compute-optimizer-automation" => services::compute_optimizer_automation::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
