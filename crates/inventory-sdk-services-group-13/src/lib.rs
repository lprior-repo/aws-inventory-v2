mod services {
pub(crate) mod cloudwatch_logs;
pub(crate) mod cloudwatchomni;
pub(crate) mod codeartifact;
pub(crate) mod codebuild;
pub(crate) mod codecommit;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cloudwatch-logs" => services::cloudwatch_logs::supports(operation),
"cloudwatchomni" => services::cloudwatchomni::supports(operation),
"codeartifact" => services::codeartifact::supports(operation),
"codebuild" => services::codebuild::supports(operation),
"codecommit" => services::codecommit::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cloudwatch-logs" => services::cloudwatch_logs::invoke(context, operation, input).await,
"cloudwatchomni" => services::cloudwatchomni::invoke(context, operation, input).await,
"codeartifact" => services::codeartifact::invoke(context, operation, input).await,
"codebuild" => services::codebuild::invoke(context, operation, input).await,
"codecommit" => services::codecommit::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
