mod services {
pub(crate) mod config_service;
pub(crate) mod connect;
pub(crate) mod connectcampaigns;
pub(crate) mod connectcampaignsv2;
pub(crate) mod connectcases;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"config-service" => services::config_service::supports(operation),
"connect" => services::connect::supports(operation),
"connectcampaigns" => services::connectcampaigns::supports(operation),
"connectcampaignsv2" => services::connectcampaignsv2::supports(operation),
"connectcases" => services::connectcases::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"config-service" => services::config_service::invoke(context, operation, input).await,
"connect" => services::connect::invoke(context, operation, input).await,
"connectcampaigns" => services::connectcampaigns::invoke(context, operation, input).await,
"connectcampaignsv2" => services::connectcampaignsv2::invoke(context, operation, input).await,
"connectcases" => services::connectcases::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
