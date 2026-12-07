mod services {
pub(crate) mod opensearch;
pub(crate) mod opensearchmemory;
pub(crate) mod opensearchserverless;
pub(crate) mod organizations;
pub(crate) mod osis;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"opensearch" => services::opensearch::supports(operation),
"opensearchmemory" => services::opensearchmemory::supports(operation),
"opensearchserverless" => services::opensearchserverless::supports(operation),
"organizations" => services::organizations::supports(operation),
"osis" => services::osis::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"opensearch" => services::opensearch::invoke(context, operation, input).await,
"opensearchmemory" => services::opensearchmemory::invoke(context, operation, input).await,
"opensearchserverless" => services::opensearchserverless::invoke(context, operation, input).await,
"organizations" => services::organizations::invoke(context, operation, input).await,
"osis" => services::osis::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
