mod services {
pub(crate) mod direct_connect;
pub(crate) mod dlm;
pub(crate) mod docdb;
pub(crate) mod docdb_elastic;
pub(crate) mod drs;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"direct-connect" => services::direct_connect::supports(operation),
"dlm" => services::dlm::supports(operation),
"docdb" => services::docdb::supports(operation),
"docdb-elastic" => services::docdb_elastic::supports(operation),
"drs" => services::drs::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"direct-connect" => services::direct_connect::invoke(context, operation, input).await,
"dlm" => services::dlm::invoke(context, operation, input).await,
"docdb" => services::docdb::invoke(context, operation, input).await,
"docdb-elastic" => services::docdb_elastic::invoke(context, operation, input).await,
"drs" => services::drs::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
