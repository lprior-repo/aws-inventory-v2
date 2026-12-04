mod services {
pub(crate) mod storage_gateway;
pub(crate) mod supplychain;
pub(crate) mod timestream_influxdb;
pub(crate) mod timestream_query;
pub(crate) mod timestream_write;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"storage-gateway" => services::storage_gateway::supports(operation),
"supplychain" => services::supplychain::supports(operation),
"timestream-influxdb" => services::timestream_influxdb::supports(operation),
"timestream-query" => services::timestream_query::supports(operation),
"timestream-write" => services::timestream_write::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"storage-gateway" => services::storage_gateway::invoke(context, operation, input).await,
"supplychain" => services::supplychain::invoke(context, operation, input).await,
"timestream-influxdb" => services::timestream_influxdb::invoke(context, operation, input).await,
"timestream-query" => services::timestream_query::invoke(context, operation, input).await,
"timestream-write" => services::timestream_write::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
