mod services {
pub(crate) mod healthlake;
pub(crate) mod iam;
pub(crate) mod identitystore;
pub(crate) mod imagebuilder;
pub(crate) mod inspector;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"healthlake" => services::healthlake::supports(operation),
"iam" => services::iam::supports(operation),
"identitystore" => services::identitystore::supports(operation),
"imagebuilder" => services::imagebuilder::supports(operation),
"inspector" => services::inspector::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"healthlake" => services::healthlake::invoke(context, operation, input).await,
"iam" => services::iam::invoke(context, operation, input).await,
"identitystore" => services::identitystore::invoke(context, operation, input).await,
"imagebuilder" => services::imagebuilder::invoke(context, operation, input).await,
"inspector" => services::inspector::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
