mod services {
pub(crate) mod codepipeline;
pub(crate) mod codestar_connections;
pub(crate) mod codestar_notifications;
pub(crate) mod cognito_identity;
pub(crate) mod cognito_identity_provider;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"codepipeline" => services::codepipeline::supports(operation),
"codestar-connections" => services::codestar_connections::supports(operation),
"codestar-notifications" => services::codestar_notifications::supports(operation),
"cognito-identity" => services::cognito_identity::supports(operation),
"cognito-identity-provider" => services::cognito_identity_provider::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"codepipeline" => services::codepipeline::invoke(context, operation, input).await,
"codestar-connections" => services::codestar_connections::invoke(context, operation, input).await,
"codestar-notifications" => services::codestar_notifications::invoke(context, operation, input).await,
"cognito-identity" => services::cognito_identity::invoke(context, operation, input).await,
"cognito-identity-provider" => services::cognito_identity_provider::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
