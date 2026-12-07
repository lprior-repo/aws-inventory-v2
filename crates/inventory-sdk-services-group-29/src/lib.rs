mod services {
pub(crate) mod gameliftstreams;
pub(crate) mod glacier;
pub(crate) mod global_accelerator;
pub(crate) mod glue;
pub(crate) mod greengrassv2;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"gameliftstreams" => services::gameliftstreams::supports(operation),
"glacier" => services::glacier::supports(operation),
"global-accelerator" => services::global_accelerator::supports(operation),
"glue" => services::glue::supports(operation),
"greengrassv2" => services::greengrassv2::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"gameliftstreams" => services::gameliftstreams::invoke(context, operation, input).await,
"glacier" => services::glacier::invoke(context, operation, input).await,
"global-accelerator" => services::global_accelerator::invoke(context, operation, input).await,
"glue" => services::glue::invoke(context, operation, input).await,
"greengrassv2" => services::greengrassv2::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
