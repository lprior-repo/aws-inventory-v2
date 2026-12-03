mod services {
pub(crate) mod eventbridgev2;
pub(crate) mod firehose;
pub(crate) mod fis;
pub(crate) mod forecast;
pub(crate) mod frauddetector;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"eventbridgev2" => services::eventbridgev2::supports(operation),
"firehose" => services::firehose::supports(operation),
"fis" => services::fis::supports(operation),
"forecast" => services::forecast::supports(operation),
"frauddetector" => services::frauddetector::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"eventbridgev2" => services::eventbridgev2::invoke(context, operation, input).await,
"firehose" => services::firehose::invoke(context, operation, input).await,
"fis" => services::fis::invoke(context, operation, input).await,
"forecast" => services::forecast::invoke(context, operation, input).await,
"frauddetector" => services::frauddetector::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
