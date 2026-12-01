mod services {
pub(crate) mod auto_scaling;
pub(crate) mod auto_scaling_plans;
pub(crate) mod b2bi;
pub(crate) mod backup;
pub(crate) mod backup_external;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"auto-scaling" => services::auto_scaling::supports(operation),
"auto-scaling-plans" => services::auto_scaling_plans::supports(operation),
"b2bi" => services::b2bi::supports(operation),
"backup" => services::backup::supports(operation),
"backup-external" => services::backup_external::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"auto-scaling" => services::auto_scaling::invoke(context, operation, input).await,
"auto-scaling-plans" => services::auto_scaling_plans::invoke(context, operation, input).await,
"b2bi" => services::b2bi::invoke(context, operation, input).await,
"backup" => services::backup::invoke(context, operation, input).await,
"backup-external" => services::backup_external::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
