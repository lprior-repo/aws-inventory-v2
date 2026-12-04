mod services {
pub(crate) mod cognito_identity;
pub(crate) mod cognito_identity_provider;
pub(crate) mod cognito_sync;
pub(crate) mod comprehend;
pub(crate) mod comprehendmedical;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cognito-identity" => services::cognito_identity::supports(operation),
"cognito-identity-provider" => services::cognito_identity_provider::supports(operation),
"cognito-sync" => services::cognito_sync::supports(operation),
"comprehend" => services::comprehend::supports(operation),
"comprehendmedical" => services::comprehendmedical::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cognito-identity" => services::cognito_identity::invoke(context, operation, input).await,
"cognito-identity-provider" => services::cognito_identity_provider::invoke(context, operation, input).await,
"cognito-sync" => services::cognito_sync::invoke(context, operation, input).await,
"comprehend" => services::comprehend::invoke(context, operation, input).await,
"comprehendmedical" => services::comprehendmedical::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
