mod services {
pub(crate) mod polly;
pub(crate) mod qbusiness;
pub(crate) mod qconnect;
pub(crate) mod quicksight;
pub(crate) mod ram;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"polly" => services::polly::supports(operation),
"qbusiness" => services::qbusiness::supports(operation),
"qconnect" => services::qconnect::supports(operation),
"quicksight" => services::quicksight::supports(operation),
"ram" => services::ram::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"polly" => services::polly::invoke(context, operation, input).await,
"qbusiness" => services::qbusiness::invoke(context, operation, input).await,
"qconnect" => services::qconnect::invoke(context, operation, input).await,
"quicksight" => services::quicksight::invoke(context, operation, input).await,
"ram" => services::ram::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
