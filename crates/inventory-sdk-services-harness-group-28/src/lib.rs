mod services {
pub(crate) mod iottwinmaker;
pub(crate) mod ivs;
pub(crate) mod ivs_realtime;
pub(crate) mod ivschat;
pub(crate) mod kafka;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"iottwinmaker" => services::iottwinmaker::supports(operation),
"ivs" => services::ivs::supports(operation),
"ivs-realtime" => services::ivs_realtime::supports(operation),
"ivschat" => services::ivschat::supports(operation),
"kafka" => services::kafka::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"iottwinmaker" => services::iottwinmaker::invoke(context, operation, input).await,
"ivs" => services::ivs::invoke(context, operation, input).await,
"ivs-realtime" => services::ivs_realtime::invoke(context, operation, input).await,
"ivschat" => services::ivschat::invoke(context, operation, input).await,
"kafka" => services::kafka::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
