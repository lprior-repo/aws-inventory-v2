mod services {
pub(crate) mod bcm_pricing_calculator;
pub(crate) mod bedrock;
pub(crate) mod bedrock_agent;
pub(crate) mod bedrock_agentcore_control;
pub(crate) mod bedrock_data_automation;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"bcm-pricing-calculator" => services::bcm_pricing_calculator::supports(operation),
"bedrock" => services::bedrock::supports(operation),
"bedrock-agent" => services::bedrock_agent::supports(operation),
"bedrock-agentcore-control" => services::bedrock_agentcore_control::supports(operation),
"bedrock-data-automation" => services::bedrock_data_automation::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"bcm-pricing-calculator" => services::bcm_pricing_calculator::invoke(context, operation, input).await,
"bedrock" => services::bedrock::invoke(context, operation, input).await,
"bedrock-agent" => services::bedrock_agent::invoke(context, operation, input).await,
"bedrock-agentcore-control" => services::bedrock_agentcore_control::invoke(context, operation, input).await,
"bedrock-data-automation" => services::bedrock_data_automation::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
