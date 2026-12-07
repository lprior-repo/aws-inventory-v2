mod services {
pub(crate) mod datasync;
pub(crate) mod datazone;
pub(crate) mod dax;
pub(crate) mod deadline;
pub(crate) mod detective;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"datasync" => services::datasync::supports(operation),
"datazone" => services::datazone::supports(operation),
"dax" => services::dax::supports(operation),
"deadline" => services::deadline::supports(operation),
"detective" => services::detective::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"datasync" => services::datasync::invoke(context, operation, input).await,
"datazone" => services::datazone::invoke(context, operation, input).await,
"dax" => services::dax::invoke(context, operation, input).await,
"deadline" => services::deadline::invoke(context, operation, input).await,
"detective" => services::detective::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
