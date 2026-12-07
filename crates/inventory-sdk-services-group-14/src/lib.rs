mod services {
pub(crate) mod codeconnections;
pub(crate) mod codedeploy;
pub(crate) mod codeguru_reviewer;
pub(crate) mod codeguru_security;
pub(crate) mod codeguruprofiler;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"codeconnections" => services::codeconnections::supports(operation),
"codedeploy" => services::codedeploy::supports(operation),
"codeguru-reviewer" => services::codeguru_reviewer::supports(operation),
"codeguru-security" => services::codeguru_security::supports(operation),
"codeguruprofiler" => services::codeguruprofiler::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"codeconnections" => services::codeconnections::invoke(context, operation, input).await,
"codedeploy" => services::codedeploy::invoke(context, operation, input).await,
"codeguru-reviewer" => services::codeguru_reviewer::invoke(context, operation, input).await,
"codeguru-security" => services::codeguru_security::invoke(context, operation, input).await,
"codeguruprofiler" => services::codeguruprofiler::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
