mod services {
pub(crate) mod connectcampaignsv2;
pub(crate) mod connectcases;
pub(crate) mod connecthealth;
pub(crate) mod continuum;
pub(crate) mod controltower;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"connectcampaignsv2" => services::connectcampaignsv2::supports(operation),
"connectcases" => services::connectcases::supports(operation),
"connecthealth" => services::connecthealth::supports(operation),
"continuum" => services::continuum::supports(operation),
"controltower" => services::controltower::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"connectcampaignsv2" => services::connectcampaignsv2::invoke(context, operation, input).await,
"connectcases" => services::connectcases::invoke(context, operation, input).await,
"connecthealth" => services::connecthealth::invoke(context, operation, input).await,
"continuum" => services::continuum::invoke(context, operation, input).await,
"controltower" => services::controltower::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
