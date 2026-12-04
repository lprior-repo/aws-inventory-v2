mod services {
pub(crate) mod mediaconvert;
pub(crate) mod medialive;
pub(crate) mod mediapackage;
pub(crate) mod mediapackage_vod;
pub(crate) mod mediapackagev2;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"mediaconvert" => services::mediaconvert::supports(operation),
"medialive" => services::medialive::supports(operation),
"mediapackage" => services::mediapackage::supports(operation),
"mediapackage-vod" => services::mediapackage_vod::supports(operation),
"mediapackagev2" => services::mediapackagev2::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"mediaconvert" => services::mediaconvert::invoke(context, operation, input).await,
"medialive" => services::medialive::invoke(context, operation, input).await,
"mediapackage" => services::mediapackage::invoke(context, operation, input).await,
"mediapackage-vod" => services::mediapackage_vod::invoke(context, operation, input).await,
"mediapackagev2" => services::mediapackagev2::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
