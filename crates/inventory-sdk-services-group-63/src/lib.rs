mod services {
pub(crate) mod ssm_sap;
pub(crate) mod sso_admin;
pub(crate) mod storage_gateway;
pub(crate) mod sts;
pub(crate) mod supplychain;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"ssm-sap" => services::ssm_sap::supports(operation),
"sso-admin" => services::sso_admin::supports(operation),
"storage-gateway" => services::storage_gateway::supports(operation),
"sts" => services::sts::supports(operation),
"supplychain" => services::supplychain::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"ssm-sap" => services::ssm_sap::invoke(context, operation, input).await,
"sso-admin" => services::sso_admin::invoke(context, operation, input).await,
"storage-gateway" => services::storage_gateway::invoke(context, operation, input).await,
"sts" => services::sts::invoke(context, operation, input).await,
"supplychain" => services::supplychain::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
