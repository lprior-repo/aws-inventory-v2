mod services {
pub(crate) mod migrationhub_config;
pub(crate) mod migrationhuborchestrator;
pub(crate) mod migrationhubstrategy;
pub(crate) mod mq;
pub(crate) mod mwaa;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"migrationhub-config" => services::migrationhub_config::supports(operation),
"migrationhuborchestrator" => services::migrationhuborchestrator::supports(operation),
"migrationhubstrategy" => services::migrationhubstrategy::supports(operation),
"mq" => services::mq::supports(operation),
"mwaa" => services::mwaa::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"migrationhub-config" => services::migrationhub_config::invoke(context, operation, input).await,
"migrationhuborchestrator" => services::migrationhuborchestrator::invoke(context, operation, input).await,
"migrationhubstrategy" => services::migrationhubstrategy::invoke(context, operation, input).await,
"mq" => services::mq::invoke(context, operation, input).await,
"mwaa" => services::mwaa::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
