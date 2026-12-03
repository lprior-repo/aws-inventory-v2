mod services {
pub(crate) mod cost_and_usage_report_service;
pub(crate) mod credentialbroker_control;
pub(crate) mod customer_profiles;
pub(crate) mod data_pipeline;
pub(crate) mod database_migration_service;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cost-and-usage-report-service" => services::cost_and_usage_report_service::supports(operation),
"credentialbroker-control" => services::credentialbroker_control::supports(operation),
"customer-profiles" => services::customer_profiles::supports(operation),
"data-pipeline" => services::data_pipeline::supports(operation),
"database-migration-service" => services::database_migration_service::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cost-and-usage-report-service" => services::cost_and_usage_report_service::invoke(context, operation, input).await,
"credentialbroker-control" => services::credentialbroker_control::invoke(context, operation, input).await,
"customer-profiles" => services::customer_profiles::invoke(context, operation, input).await,
"data-pipeline" => services::data_pipeline::invoke(context, operation, input).await,
"database-migration-service" => services::database_migration_service::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
