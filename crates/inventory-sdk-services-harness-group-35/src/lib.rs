mod services {
pub(crate) mod mediastore;
pub(crate) mod mediatailor;
pub(crate) mod medical_imaging;
pub(crate) mod mgn;
pub(crate) mod migration_hub_refactor_spaces;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"mediastore" => services::mediastore::supports(operation),
"mediatailor" => services::mediatailor::supports(operation),
"medical-imaging" => services::medical_imaging::supports(operation),
"mgn" => services::mgn::supports(operation),
"migration-hub-refactor-spaces" => services::migration_hub_refactor_spaces::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"mediastore" => services::mediastore::invoke(context, operation, input).await,
"mediatailor" => services::mediatailor::invoke(context, operation, input).await,
"medical-imaging" => services::medical_imaging::invoke(context, operation, input).await,
"mgn" => services::mgn::invoke(context, operation, input).await,
"migration-hub-refactor-spaces" => services::migration_hub_refactor_spaces::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
