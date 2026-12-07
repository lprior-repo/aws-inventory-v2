mod services {
pub(crate) mod timestream_query;
pub(crate) mod timestream_write;
pub(crate) mod transcribe;
pub(crate) mod transfer;
pub(crate) mod translate;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"timestream-query" => services::timestream_query::supports(operation),
"timestream-write" => services::timestream_write::supports(operation),
"transcribe" => services::transcribe::supports(operation),
"transfer" => services::transfer::supports(operation),
"translate" => services::translate::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"timestream-query" => services::timestream_query::invoke(context, operation, input).await,
"timestream-write" => services::timestream_write::invoke(context, operation, input).await,
"transcribe" => services::transcribe::invoke(context, operation, input).await,
"transfer" => services::transfer::invoke(context, operation, input).await,
"translate" => services::translate::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
