mod services {
pub(crate) mod securityhub;
pub(crate) mod securitylake;
pub(crate) mod serverlessapplicationrepository;
pub(crate) mod service_catalog;
pub(crate) mod service_catalog_appregistry;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"securityhub" => services::securityhub::supports(operation),
"securitylake" => services::securitylake::supports(operation),
"serverlessapplicationrepository" => services::serverlessapplicationrepository::supports(operation),
"service-catalog" => services::service_catalog::supports(operation),
"service-catalog-appregistry" => services::service_catalog_appregistry::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"securityhub" => services::securityhub::invoke(context, operation, input).await,
"securitylake" => services::securitylake::invoke(context, operation, input).await,
"serverlessapplicationrepository" => services::serverlessapplicationrepository::invoke(context, operation, input).await,
"service-catalog" => services::service_catalog::invoke(context, operation, input).await,
"service-catalog-appregistry" => services::service_catalog_appregistry::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
