mod services {
pub(crate) mod codebuild;
pub(crate) mod codecommit;
pub(crate) mod codeconnections;
pub(crate) mod codedeploy;
pub(crate) mod codeguru_reviewer;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"codebuild" => services::codebuild::supports(operation),
"codecommit" => services::codecommit::supports(operation),
"codeconnections" => services::codeconnections::supports(operation),
"codedeploy" => services::codedeploy::supports(operation),
"codeguru-reviewer" => services::codeguru_reviewer::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"codebuild" => services::codebuild::invoke(context, operation, input).await,
"codecommit" => services::codecommit::invoke(context, operation, input).await,
"codeconnections" => services::codeconnections::invoke(context, operation, input).await,
"codedeploy" => services::codedeploy::invoke(context, operation, input).await,
"codeguru-reviewer" => services::codeguru_reviewer::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
