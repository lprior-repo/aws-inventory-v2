mod services {
pub(crate) mod secrets_manager;
pub(crate) mod securityagent;
pub(crate) mod serverlessapplicationrepository;
pub(crate) mod service_quotas;
pub(crate) mod ses;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"secrets-manager" => services::secrets_manager::supports(operation),
"securityagent" => services::securityagent::supports(operation),
"serverlessapplicationrepository" => services::serverlessapplicationrepository::supports(operation),
"service-quotas" => services::service_quotas::supports(operation),
"ses" => services::ses::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"secrets-manager" => services::secrets_manager::invoke(context, operation, input).await,
"securityagent" => services::securityagent::invoke(context, operation, input).await,
"serverlessapplicationrepository" => services::serverlessapplicationrepository::invoke(context, operation, input).await,
"service-quotas" => services::service_quotas::invoke(context, operation, input).await,
"ses" => services::ses::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
