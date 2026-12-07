mod services {
pub(crate) mod fms;
pub(crate) mod forecast;
pub(crate) mod frauddetector;
pub(crate) mod fsx;
pub(crate) mod gamelift;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"fms" => services::fms::supports(operation),
"forecast" => services::forecast::supports(operation),
"frauddetector" => services::frauddetector::supports(operation),
"fsx" => services::fsx::supports(operation),
"gamelift" => services::gamelift::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"fms" => services::fms::invoke(context, operation, input).await,
"forecast" => services::forecast::invoke(context, operation, input).await,
"frauddetector" => services::frauddetector::invoke(context, operation, input).await,
"fsx" => services::fsx::invoke(context, operation, input).await,
"gamelift" => services::gamelift::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
