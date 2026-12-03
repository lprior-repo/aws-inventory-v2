mod services {
pub(crate) mod ivschat;
pub(crate) mod kafka;
pub(crate) mod kafkaconnect;
pub(crate) mod kendra;
pub(crate) mod kendra_ranking;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"ivschat" => services::ivschat::supports(operation),
"kafka" => services::kafka::supports(operation),
"kafkaconnect" => services::kafkaconnect::supports(operation),
"kendra" => services::kendra::supports(operation),
"kendra-ranking" => services::kendra_ranking::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"ivschat" => services::ivschat::invoke(context, operation, input).await,
"kafka" => services::kafka::invoke(context, operation, input).await,
"kafkaconnect" => services::kafkaconnect::invoke(context, operation, input).await,
"kendra" => services::kendra::invoke(context, operation, input).await,
"kendra-ranking" => services::kendra_ranking::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
