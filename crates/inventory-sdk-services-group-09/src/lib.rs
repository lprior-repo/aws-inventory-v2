mod services {
pub(crate) mod bedrock_runtime;
pub(crate) mod billing;
pub(crate) mod billingconductor;
pub(crate) mod braket;
pub(crate) mod budgets;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"bedrock-runtime" => services::bedrock_runtime::supports(operation),
"billing" => services::billing::supports(operation),
"billingconductor" => services::billingconductor::supports(operation),
"braket" => services::braket::supports(operation),
"budgets" => services::budgets::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"bedrock-runtime" => services::bedrock_runtime::invoke(context, operation, input).await,
"billing" => services::billing::invoke(context, operation, input).await,
"billingconductor" => services::billingconductor::invoke(context, operation, input).await,
"braket" => services::braket::invoke(context, operation, input).await,
"budgets" => services::budgets::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
