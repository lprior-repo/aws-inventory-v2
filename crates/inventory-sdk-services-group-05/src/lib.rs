mod services {
pub(crate) mod appsync;
pub(crate) mod arc_region_switch;
pub(crate) mod arc_zonal_shift;
pub(crate) mod athena;
pub(crate) mod auditmanager;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"appsync" => services::appsync::supports(operation),
"arc-region-switch" => services::arc_region_switch::supports(operation),
"arc-zonal-shift" => services::arc_zonal_shift::supports(operation),
"athena" => services::athena::supports(operation),
"auditmanager" => services::auditmanager::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"appsync" => services::appsync::invoke(context, operation, input).await,
"arc-region-switch" => services::arc_region_switch::invoke(context, operation, input).await,
"arc-zonal-shift" => services::arc_zonal_shift::invoke(context, operation, input).await,
"athena" => services::athena::invoke(context, operation, input).await,
"auditmanager" => services::auditmanager::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
