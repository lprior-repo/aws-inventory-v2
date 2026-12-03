mod services {
pub(crate) mod marketplace_agreement;
pub(crate) mod mediaconnect;
pub(crate) mod mediaconvert;
pub(crate) mod medialive;
pub(crate) mod mediapackage;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"marketplace-agreement" => services::marketplace_agreement::supports(operation),
"mediaconnect" => services::mediaconnect::supports(operation),
"mediaconvert" => services::mediaconvert::supports(operation),
"medialive" => services::medialive::supports(operation),
"mediapackage" => services::mediapackage::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"marketplace-agreement" => services::marketplace_agreement::invoke(context, operation, input).await,
"mediaconnect" => services::mediaconnect::invoke(context, operation, input).await,
"mediaconvert" => services::mediaconvert::invoke(context, operation, input).await,
"medialive" => services::medialive::invoke(context, operation, input).await,
"mediapackage" => services::mediapackage::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
