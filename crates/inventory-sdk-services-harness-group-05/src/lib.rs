mod services {
pub(crate) mod b2bi;
pub(crate) mod backup;
pub(crate) mod backup_gateway;
pub(crate) mod backupsearch;
pub(crate) mod batch;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"b2bi" => services::b2bi::supports(operation),
"backup" => services::backup::supports(operation),
"backup-gateway" => services::backup_gateway::supports(operation),
"backupsearch" => services::backupsearch::supports(operation),
"batch" => services::batch::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"b2bi" => services::b2bi::invoke(context, operation, input).await,
"backup" => services::backup::invoke(context, operation, input).await,
"backup-gateway" => services::backup_gateway::invoke(context, operation, input).await,
"backupsearch" => services::backupsearch::invoke(context, operation, input).await,
"batch" => services::batch::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
