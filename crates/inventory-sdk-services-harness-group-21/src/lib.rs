mod services {
pub(crate) mod emr_containers;
pub(crate) mod emr_serverless;
pub(crate) mod endusermessaging;
pub(crate) mod entityresolution;
pub(crate) mod eventbridge;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"emr-containers" => services::emr_containers::supports(operation),
"emr-serverless" => services::emr_serverless::supports(operation),
"endusermessaging" => services::endusermessaging::supports(operation),
"entityresolution" => services::entityresolution::supports(operation),
"eventbridge" => services::eventbridge::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"emr-containers" => services::emr_containers::invoke(context, operation, input).await,
"emr-serverless" => services::emr_serverless::invoke(context, operation, input).await,
"endusermessaging" => services::endusermessaging::invoke(context, operation, input).await,
"entityresolution" => services::entityresolution::invoke(context, operation, input).await,
"eventbridge" => services::eventbridge::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
