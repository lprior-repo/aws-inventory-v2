mod services {
pub(crate) mod mediapackage_vod;
pub(crate) mod mediapackagev2;
pub(crate) mod mediastore;
pub(crate) mod mediatailor;
pub(crate) mod medical_imaging;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"mediapackage-vod" => services::mediapackage_vod::supports(operation),
"mediapackagev2" => services::mediapackagev2::supports(operation),
"mediastore" => services::mediastore::supports(operation),
"mediatailor" => services::mediatailor::supports(operation),
"medical-imaging" => services::medical_imaging::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"mediapackage-vod" => services::mediapackage_vod::invoke(context, operation, input).await,
"mediapackagev2" => services::mediapackagev2::invoke(context, operation, input).await,
"mediastore" => services::mediastore::invoke(context, operation, input).await,
"mediatailor" => services::mediatailor::invoke(context, operation, input).await,
"medical-imaging" => services::medical_imaging::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
