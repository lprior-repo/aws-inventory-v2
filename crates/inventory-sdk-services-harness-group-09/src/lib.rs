mod services {
pub(crate) mod cloudformation;
pub(crate) mod cloudfront;
pub(crate) mod cloudsearch;
pub(crate) mod cloudtrail;
pub(crate) mod cloudwatch;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cloudformation" => services::cloudformation::supports(operation),
"cloudfront" => services::cloudfront::supports(operation),
"cloudsearch" => services::cloudsearch::supports(operation),
"cloudtrail" => services::cloudtrail::supports(operation),
"cloudwatch" => services::cloudwatch::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cloudformation" => services::cloudformation::invoke(context, operation, input).await,
"cloudfront" => services::cloudfront::invoke(context, operation, input).await,
"cloudsearch" => services::cloudsearch::invoke(context, operation, input).await,
"cloudtrail" => services::cloudtrail::invoke(context, operation, input).await,
"cloudwatch" => services::cloudwatch::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
