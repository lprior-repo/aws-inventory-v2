mod services {
pub(crate) mod route_53;
pub(crate) mod route53_recovery_control_config;
pub(crate) mod route53profiles;
pub(crate) mod route53resolver;
pub(crate) mod rtbfabric;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"route-53" => services::route_53::supports(operation),
"route53-recovery-control-config" => services::route53_recovery_control_config::supports(operation),
"route53profiles" => services::route53profiles::supports(operation),
"route53resolver" => services::route53resolver::supports(operation),
"rtbfabric" => services::rtbfabric::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"route-53" => services::route_53::invoke(context, operation, input).await,
"route53-recovery-control-config" => services::route53_recovery_control_config::invoke(context, operation, input).await,
"route53profiles" => services::route53profiles::invoke(context, operation, input).await,
"route53resolver" => services::route53resolver::invoke(context, operation, input).await,
"rtbfabric" => services::rtbfabric::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
