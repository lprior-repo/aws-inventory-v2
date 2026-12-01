mod services {
pub(crate) mod accessanalyzer;
pub(crate) mod account;
pub(crate) mod account_access;
pub(crate) mod acm;
pub(crate) mod acm_pca;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"accessanalyzer" => services::accessanalyzer::supports(operation),
"account" => services::account::supports(operation),
"account-access" => services::account_access::supports(operation),
"acm" => services::acm::supports(operation),
"acm-pca" => services::acm_pca::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"accessanalyzer" => services::accessanalyzer::invoke(context, operation, input).await,
"account" => services::account::invoke(context, operation, input).await,
"account-access" => services::account_access::invoke(context, operation, input).await,
"acm" => services::acm::invoke(context, operation, input).await,
"acm-pca" => services::acm_pca::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
