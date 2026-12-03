mod services {
pub(crate) mod outposts;
pub(crate) mod partnercentral_revenue_measurement;
pub(crate) mod payment_cryptography;
pub(crate) mod pca_connector_ad;
pub(crate) mod pca_connector_scep;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"outposts" => services::outposts::supports(operation),
"partnercentral-revenue-measurement" => services::partnercentral_revenue_measurement::supports(operation),
"payment-cryptography" => services::payment_cryptography::supports(operation),
"pca-connector-ad" => services::pca_connector_ad::supports(operation),
"pca-connector-scep" => services::pca_connector_scep::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"outposts" => services::outposts::invoke(context, operation, input).await,
"partnercentral-revenue-measurement" => services::partnercentral_revenue_measurement::invoke(context, operation, input).await,
"payment-cryptography" => services::payment_cryptography::invoke(context, operation, input).await,
"pca-connector-ad" => services::pca_connector_ad::invoke(context, operation, input).await,
"pca-connector-scep" => services::pca_connector_scep::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
