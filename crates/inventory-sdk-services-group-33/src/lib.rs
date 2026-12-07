mod services {
pub(crate) mod iotsecuretunneling;
pub(crate) mod iotsitewise;
pub(crate) mod iotthingsgraph;
pub(crate) mod iottwinmaker;
pub(crate) mod ivs;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"iotsecuretunneling" => services::iotsecuretunneling::supports(operation),
"iotsitewise" => services::iotsitewise::supports(operation),
"iotthingsgraph" => services::iotthingsgraph::supports(operation),
"iottwinmaker" => services::iottwinmaker::supports(operation),
"ivs" => services::ivs::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"iotsecuretunneling" => services::iotsecuretunneling::invoke(context, operation, input).await,
"iotsitewise" => services::iotsitewise::invoke(context, operation, input).await,
"iotthingsgraph" => services::iotthingsgraph::invoke(context, operation, input).await,
"iottwinmaker" => services::iottwinmaker::invoke(context, operation, input).await,
"ivs" => services::ivs::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
