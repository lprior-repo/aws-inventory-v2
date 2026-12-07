mod services {
pub(crate) mod route53_recovery_readiness;
pub(crate) mod route53globalresolver;
pub(crate) mod route53profiles;
pub(crate) mod route53resolver;
pub(crate) mod rtbfabric;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"route53-recovery-readiness" => services::route53_recovery_readiness::supports(operation),
"route53globalresolver" => services::route53globalresolver::supports(operation),
"route53profiles" => services::route53profiles::supports(operation),
"route53resolver" => services::route53resolver::supports(operation),
"rtbfabric" => services::rtbfabric::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"route53-recovery-readiness" => services::route53_recovery_readiness::invoke(context, operation, input).await,
"route53globalresolver" => services::route53globalresolver::invoke(context, operation, input).await,
"route53profiles" => services::route53profiles::invoke(context, operation, input).await,
"route53resolver" => services::route53resolver::invoke(context, operation, input).await,
"rtbfabric" => services::rtbfabric::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
