mod services {
pub(crate) mod bedrock_agentcore_control;
pub(crate) mod bedrock_data_automation;
pub(crate) mod budgets;
pub(crate) mod chatbot;
pub(crate) mod chime_sdk_media_pipelines;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"bedrock-agentcore-control" => services::bedrock_agentcore_control::supports(operation),
"bedrock-data-automation" => services::bedrock_data_automation::supports(operation),
"budgets" => services::budgets::supports(operation),
"chatbot" => services::chatbot::supports(operation),
"chime-sdk-media-pipelines" => services::chime_sdk_media_pipelines::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"bedrock-agentcore-control" => services::bedrock_agentcore_control::invoke(context, operation, input).await,
"bedrock-data-automation" => services::bedrock_data_automation::invoke(context, operation, input).await,
"budgets" => services::budgets::invoke(context, operation, input).await,
"chatbot" => services::chatbot::invoke(context, operation, input).await,
"chime-sdk-media-pipelines" => services::chime_sdk_media_pipelines::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
