mod services {
pub(crate) mod bcm_dashboards;
pub(crate) mod bcm_data_exports;
pub(crate) mod bcm_pricing_calculator;
pub(crate) mod bedrock;
pub(crate) mod bedrock_agent;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"bcm-dashboards" => services::bcm_dashboards::supports(operation),
"bcm-data-exports" => services::bcm_data_exports::supports(operation),
"bcm-pricing-calculator" => services::bcm_pricing_calculator::supports(operation),
"bedrock" => services::bedrock::supports(operation),
"bedrock-agent" => services::bedrock_agent::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"bcm-dashboards" => services::bcm_dashboards::invoke(context, operation, input).await,
"bcm-data-exports" => services::bcm_data_exports::invoke(context, operation, input).await,
"bcm-pricing-calculator" => services::bcm_pricing_calculator::invoke(context, operation, input).await,
"bedrock" => services::bedrock::invoke(context, operation, input).await,
"bedrock-agent" => services::bedrock_agent::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
