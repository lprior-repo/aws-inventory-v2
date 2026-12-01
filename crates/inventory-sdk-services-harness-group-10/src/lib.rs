mod services {
pub(crate) mod cloudwatch_events;
pub(crate) mod cloudwatch_logs;
pub(crate) mod cloudwatchomni;
pub(crate) mod codeartifact;
pub(crate) mod codecommit;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cloudwatch-events" => services::cloudwatch_events::supports(operation),
"cloudwatch-logs" => services::cloudwatch_logs::supports(operation),
"cloudwatchomni" => services::cloudwatchomni::supports(operation),
"codeartifact" => services::codeartifact::supports(operation),
"codecommit" => services::codecommit::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cloudwatch-events" => services::cloudwatch_events::invoke(context, operation, input).await,
"cloudwatch-logs" => services::cloudwatch_logs::invoke(context, operation, input).await,
"cloudwatchomni" => services::cloudwatchomni::invoke(context, operation, input).await,
"codeartifact" => services::codeartifact::invoke(context, operation, input).await,
"codecommit" => services::codecommit::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
