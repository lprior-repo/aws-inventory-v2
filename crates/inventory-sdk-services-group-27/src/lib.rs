mod services {
pub(crate) mod endusermessaging;
pub(crate) mod entityresolution;
pub(crate) mod eventbridge;
pub(crate) mod eventbridgev2;
pub(crate) mod evs;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"endusermessaging" => services::endusermessaging::supports(operation),
"entityresolution" => services::entityresolution::supports(operation),
"eventbridge" => services::eventbridge::supports(operation),
"eventbridgev2" => services::eventbridgev2::supports(operation),
"evs" => services::evs::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"endusermessaging" => services::endusermessaging::invoke(context, operation, input).await,
"entityresolution" => services::entityresolution::invoke(context, operation, input).await,
"eventbridge" => services::eventbridge::invoke(context, operation, input).await,
"eventbridgev2" => services::eventbridgev2::invoke(context, operation, input).await,
"evs" => services::evs::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
