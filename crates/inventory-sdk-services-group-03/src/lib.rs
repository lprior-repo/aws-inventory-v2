mod services {
pub(crate) mod appfabric;
pub(crate) mod appflow;
pub(crate) mod appintegrations;
pub(crate) mod application_discovery_service;
pub(crate) mod application_insights;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"appfabric" => services::appfabric::supports(operation),
"appflow" => services::appflow::supports(operation),
"appintegrations" => services::appintegrations::supports(operation),
"application-discovery-service" => services::application_discovery_service::supports(operation),
"application-insights" => services::application_insights::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"appfabric" => services::appfabric::invoke(context, operation, input).await,
"appflow" => services::appflow::invoke(context, operation, input).await,
"appintegrations" => services::appintegrations::invoke(context, operation, input).await,
"application-discovery-service" => services::application_discovery_service::invoke(context, operation, input).await,
"application-insights" => services::application_insights::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
