mod services {
pub(crate) mod applicationcostprofiler;
pub(crate) mod apprunner;
pub(crate) mod appstream;
pub(crate) mod appsync;
pub(crate) mod arc_region_switch;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"applicationcostprofiler" => services::applicationcostprofiler::supports(operation),
"apprunner" => services::apprunner::supports(operation),
"appstream" => services::appstream::supports(operation),
"appsync" => services::appsync::supports(operation),
"arc-region-switch" => services::arc_region_switch::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"applicationcostprofiler" => services::applicationcostprofiler::invoke(context, operation, input).await,
"apprunner" => services::apprunner::invoke(context, operation, input).await,
"appstream" => services::appstream::invoke(context, operation, input).await,
"appsync" => services::appsync::invoke(context, operation, input).await,
"arc-region-switch" => services::arc_region_switch::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
