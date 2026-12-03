mod services {
pub(crate) mod arc_zonal_shift;
pub(crate) mod athena;
pub(crate) mod auditmanager;
pub(crate) mod auto_scaling;
pub(crate) mod auto_scaling_plans;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"arc-zonal-shift" => services::arc_zonal_shift::supports(operation),
"athena" => services::athena::supports(operation),
"auditmanager" => services::auditmanager::supports(operation),
"auto-scaling" => services::auto_scaling::supports(operation),
"auto-scaling-plans" => services::auto_scaling_plans::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"arc-zonal-shift" => services::arc_zonal_shift::invoke(context, operation, input).await,
"athena" => services::athena::invoke(context, operation, input).await,
"auditmanager" => services::auditmanager::invoke(context, operation, input).await,
"auto-scaling" => services::auto_scaling::invoke(context, operation, input).await,
"auto-scaling-plans" => services::auto_scaling_plans::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
