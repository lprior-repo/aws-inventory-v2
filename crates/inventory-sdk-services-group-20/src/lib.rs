mod services {
pub(crate) mod databrew;
pub(crate) mod dataexchange;
pub(crate) mod datasync;
pub(crate) mod datazone;
pub(crate) mod dax;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"databrew" => services::databrew::supports(operation),
"dataexchange" => services::dataexchange::supports(operation),
"datasync" => services::datasync::supports(operation),
"datazone" => services::datazone::supports(operation),
"dax" => services::dax::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"databrew" => services::databrew::invoke(context, operation, input).await,
"dataexchange" => services::dataexchange::invoke(context, operation, input).await,
"datasync" => services::datasync::invoke(context, operation, input).await,
"datazone" => services::datazone::invoke(context, operation, input).await,
"dax" => services::dax::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
