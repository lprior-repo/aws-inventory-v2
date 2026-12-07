mod services {
pub(crate) mod cloudhsm_v2;
pub(crate) mod cloudsearch;
pub(crate) mod cloudtrail;
pub(crate) mod cloudwatch;
pub(crate) mod cloudwatch_events;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cloudhsm-v2" => services::cloudhsm_v2::supports(operation),
"cloudsearch" => services::cloudsearch::supports(operation),
"cloudtrail" => services::cloudtrail::supports(operation),
"cloudwatch" => services::cloudwatch::supports(operation),
"cloudwatch-events" => services::cloudwatch_events::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cloudhsm-v2" => services::cloudhsm_v2::invoke(context, operation, input).await,
"cloudsearch" => services::cloudsearch::invoke(context, operation, input).await,
"cloudtrail" => services::cloudtrail::invoke(context, operation, input).await,
"cloudwatch" => services::cloudwatch::invoke(context, operation, input).await,
"cloudwatch-events" => services::cloudwatch_events::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
