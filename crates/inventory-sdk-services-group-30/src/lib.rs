mod services {
pub(crate) mod glue;
pub(crate) mod greengrass;
pub(crate) mod greengrassv2;
pub(crate) mod groundstation;
pub(crate) mod guardduty;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"glue" => services::glue::supports(operation),
"greengrass" => services::greengrass::supports(operation),
"greengrassv2" => services::greengrassv2::supports(operation),
"groundstation" => services::groundstation::supports(operation),
"guardduty" => services::guardduty::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"glue" => services::glue::invoke(context, operation, input).await,
"greengrass" => services::greengrass::invoke(context, operation, input).await,
"greengrassv2" => services::greengrassv2::invoke(context, operation, input).await,
"groundstation" => services::groundstation::invoke(context, operation, input).await,
"guardduty" => services::guardduty::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
