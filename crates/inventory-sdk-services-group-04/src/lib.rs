mod services {
pub(crate) mod application_signals;
pub(crate) mod applicationcostprofiler;
pub(crate) mod appmonetization;
pub(crate) mod apprunner;
pub(crate) mod appstream;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"application-signals" => services::application_signals::supports(operation),
"applicationcostprofiler" => services::applicationcostprofiler::supports(operation),
"appmonetization" => services::appmonetization::supports(operation),
"apprunner" => services::apprunner::supports(operation),
"appstream" => services::appstream::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"application-signals" => services::application_signals::invoke(context, operation, input).await,
"applicationcostprofiler" => services::applicationcostprofiler::invoke(context, operation, input).await,
"appmonetization" => services::appmonetization::invoke(context, operation, input).await,
"apprunner" => services::apprunner::invoke(context, operation, input).await,
"appstream" => services::appstream::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
