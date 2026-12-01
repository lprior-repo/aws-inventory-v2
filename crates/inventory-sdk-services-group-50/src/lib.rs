mod services {
pub(crate) mod pca_connector_ad;
pub(crate) mod pca_connector_scep;
pub(crate) mod pcs;
pub(crate) mod personalize;
pub(crate) mod pinpoint;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"pca-connector-ad" => services::pca_connector_ad::supports(operation),
"pca-connector-scep" => services::pca_connector_scep::supports(operation),
"pcs" => services::pcs::supports(operation),
"personalize" => services::personalize::supports(operation),
"pinpoint" => services::pinpoint::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"pca-connector-ad" => services::pca_connector_ad::invoke(context, operation, input).await,
"pca-connector-scep" => services::pca_connector_scep::invoke(context, operation, input).await,
"pcs" => services::pcs::invoke(context, operation, input).await,
"personalize" => services::personalize::invoke(context, operation, input).await,
"pinpoint" => services::pinpoint::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
