mod services {
pub(crate) mod codeguru_security;
pub(crate) mod codeguruprofiler;
pub(crate) mod codepipeline;
pub(crate) mod codestar_connections;
pub(crate) mod codestar_notifications;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"codeguru-security" => services::codeguru_security::supports(operation),
"codeguruprofiler" => services::codeguruprofiler::supports(operation),
"codepipeline" => services::codepipeline::supports(operation),
"codestar-connections" => services::codestar_connections::supports(operation),
"codestar-notifications" => services::codestar_notifications::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"codeguru-security" => services::codeguru_security::invoke(context, operation, input).await,
"codeguruprofiler" => services::codeguruprofiler::invoke(context, operation, input).await,
"codepipeline" => services::codepipeline::invoke(context, operation, input).await,
"codestar-connections" => services::codestar_connections::invoke(context, operation, input).await,
"codestar-notifications" => services::codestar_notifications::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
