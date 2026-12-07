mod services {
pub(crate) mod outposts;
pub(crate) mod partnercentral_revenue_measurement;
pub(crate) mod partnercentral_selling;
pub(crate) mod payment_cryptography;
pub(crate) mod payments;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"outposts" => services::outposts::supports(operation),
"partnercentral-revenue-measurement" => services::partnercentral_revenue_measurement::supports(operation),
"partnercentral-selling" => services::partnercentral_selling::supports(operation),
"payment-cryptography" => services::payment_cryptography::supports(operation),
"payments" => services::payments::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"outposts" => services::outposts::invoke(context, operation, input).await,
"partnercentral-revenue-measurement" => services::partnercentral_revenue_measurement::invoke(context, operation, input).await,
"partnercentral-selling" => services::partnercentral_selling::invoke(context, operation, input).await,
"payment-cryptography" => services::payment_cryptography::invoke(context, operation, input).await,
"payments" => services::payments::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
