mod services {
pub(crate) mod resource_groups;
pub(crate) mod rolesanywhere;
pub(crate) mod route_53;
pub(crate) mod route_53_domains;
pub(crate) mod route53_recovery_control_config;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"resource-groups" => services::resource_groups::supports(operation),
"rolesanywhere" => services::rolesanywhere::supports(operation),
"route-53" => services::route_53::supports(operation),
"route-53-domains" => services::route_53_domains::supports(operation),
"route53-recovery-control-config" => services::route53_recovery_control_config::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"resource-groups" => services::resource_groups::invoke(context, operation, input).await,
"rolesanywhere" => services::rolesanywhere::invoke(context, operation, input).await,
"route-53" => services::route_53::invoke(context, operation, input).await,
"route-53-domains" => services::route_53_domains::invoke(context, operation, input).await,
"route53-recovery-control-config" => services::route53_recovery_control_config::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
