mod services {
pub(crate) mod pricing_plan_manager;
pub(crate) mod proton;
pub(crate) mod qbusiness;
pub(crate) mod qconnect;
pub(crate) mod quicksight;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"pricing-plan-manager" => services::pricing_plan_manager::supports(operation),
"proton" => services::proton::supports(operation),
"qbusiness" => services::qbusiness::supports(operation),
"qconnect" => services::qconnect::supports(operation),
"quicksight" => services::quicksight::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"pricing-plan-manager" => services::pricing_plan_manager::invoke(context, operation, input).await,
"proton" => services::proton::invoke(context, operation, input).await,
"qbusiness" => services::qbusiness::invoke(context, operation, input).await,
"qconnect" => services::qconnect::invoke(context, operation, input).await,
"quicksight" => services::quicksight::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
