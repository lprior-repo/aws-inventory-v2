mod services {
pub(crate) mod migrationhuborchestrator;
pub(crate) mod migrationhubstrategy;
pub(crate) mod mpa;
pub(crate) mod mq;
pub(crate) mod mwaa;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"migrationhuborchestrator" => services::migrationhuborchestrator::supports(operation),
"migrationhubstrategy" => services::migrationhubstrategy::supports(operation),
"mpa" => services::mpa::supports(operation),
"mq" => services::mq::supports(operation),
"mwaa" => services::mwaa::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"migrationhuborchestrator" => services::migrationhuborchestrator::invoke(context, operation, input).await,
"migrationhubstrategy" => services::migrationhubstrategy::invoke(context, operation, input).await,
"mpa" => services::mpa::invoke(context, operation, input).await,
"mq" => services::mq::invoke(context, operation, input).await,
"mwaa" => services::mwaa::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
