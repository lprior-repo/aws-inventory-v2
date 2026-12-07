mod services {
pub(crate) mod customer_profiles;
pub(crate) mod data_pipeline;
pub(crate) mod database_migration_service;
pub(crate) mod databrew;
pub(crate) mod dataexchange;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"customer-profiles" => services::customer_profiles::supports(operation),
"data-pipeline" => services::data_pipeline::supports(operation),
"database-migration-service" => services::database_migration_service::supports(operation),
"databrew" => services::databrew::supports(operation),
"dataexchange" => services::dataexchange::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"customer-profiles" => services::customer_profiles::invoke(context, operation, input).await,
"data-pipeline" => services::data_pipeline::invoke(context, operation, input).await,
"database-migration-service" => services::database_migration_service::invoke(context, operation, input).await,
"databrew" => services::databrew::invoke(context, operation, input).await,
"dataexchange" => services::dataexchange::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
