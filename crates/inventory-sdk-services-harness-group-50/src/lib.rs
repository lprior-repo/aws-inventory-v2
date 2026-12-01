mod services {
pub(crate) mod sqs;
pub(crate) mod ssm;
pub(crate) mod ssm_incidents;
pub(crate) mod ssm_sap;
pub(crate) mod sso_admin;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"sqs" => services::sqs::supports(operation),
"ssm" => services::ssm::supports(operation),
"ssm-incidents" => services::ssm_incidents::supports(operation),
"ssm-sap" => services::ssm_sap::supports(operation),
"sso-admin" => services::sso_admin::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"sqs" => services::sqs::invoke(context, operation, input).await,
"ssm" => services::ssm::invoke(context, operation, input).await,
"ssm-incidents" => services::ssm_incidents::invoke(context, operation, input).await,
"ssm-sap" => services::ssm_sap::invoke(context, operation, input).await,
"sso-admin" => services::sso_admin::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
