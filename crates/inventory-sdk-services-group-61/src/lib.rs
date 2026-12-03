mod services {
pub(crate) mod service_quotas;
pub(crate) mod servicediscovery;
pub(crate) mod ses;
pub(crate) mod sesv2;
pub(crate) mod sfn;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"service-quotas" => services::service_quotas::supports(operation),
"servicediscovery" => services::servicediscovery::supports(operation),
"ses" => services::ses::supports(operation),
"sesv2" => services::sesv2::supports(operation),
"sfn" => services::sfn::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"service-quotas" => services::service_quotas::invoke(context, operation, input).await,
"servicediscovery" => services::servicediscovery::invoke(context, operation, input).await,
"ses" => services::ses::invoke(context, operation, input).await,
"sesv2" => services::sesv2::invoke(context, operation, input).await,
"sfn" => services::sfn::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
