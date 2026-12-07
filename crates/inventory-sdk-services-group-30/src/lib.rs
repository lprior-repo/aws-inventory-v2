mod services {
pub(crate) mod groundstation;
pub(crate) mod guardduty;
pub(crate) mod healthlake;
pub(crate) mod iam;
pub(crate) mod identitystore;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"groundstation" => services::groundstation::supports(operation),
"guardduty" => services::guardduty::supports(operation),
"healthlake" => services::healthlake::supports(operation),
"iam" => services::iam::supports(operation),
"identitystore" => services::identitystore::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"groundstation" => services::groundstation::invoke(context, operation, input).await,
"guardduty" => services::guardduty::invoke(context, operation, input).await,
"healthlake" => services::healthlake::invoke(context, operation, input).await,
"iam" => services::iam::invoke(context, operation, input).await,
"identitystore" => services::identitystore::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
