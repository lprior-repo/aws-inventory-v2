mod services {
pub(crate) mod fsx;
pub(crate) mod gamelift;
pub(crate) mod gameliftstreams;
pub(crate) mod glacier;
pub(crate) mod global_accelerator;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"fsx" => services::fsx::supports(operation),
"gamelift" => services::gamelift::supports(operation),
"gameliftstreams" => services::gameliftstreams::supports(operation),
"glacier" => services::glacier::supports(operation),
"global-accelerator" => services::global_accelerator::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"fsx" => services::fsx::invoke(context, operation, input).await,
"gamelift" => services::gamelift::invoke(context, operation, input).await,
"gameliftstreams" => services::gameliftstreams::invoke(context, operation, input).await,
"glacier" => services::glacier::invoke(context, operation, input).await,
"global-accelerator" => services::global_accelerator::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
