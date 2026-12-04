mod services {
pub(crate) mod memorydb;
pub(crate) mod mgn;
pub(crate) mod migration_hub;
pub(crate) mod migration_hub_refactor_spaces;
pub(crate) mod migrationhub_config;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"memorydb" => services::memorydb::supports(operation),
"mgn" => services::mgn::supports(operation),
"migration-hub" => services::migration_hub::supports(operation),
"migration-hub-refactor-spaces" => services::migration_hub_refactor_spaces::supports(operation),
"migrationhub-config" => services::migrationhub_config::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"memorydb" => services::memorydb::invoke(context, operation, input).await,
"mgn" => services::mgn::invoke(context, operation, input).await,
"migration-hub" => services::migration_hub::invoke(context, operation, input).await,
"migration-hub-refactor-spaces" => services::migration_hub_refactor_spaces::invoke(context, operation, input).await,
"migrationhub-config" => services::migrationhub_config::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
