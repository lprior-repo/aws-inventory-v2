mod services {
pub(crate) mod elb_proxy;
pub(crate) mod elementalinference;
pub(crate) mod emr;
pub(crate) mod emr_containers;
pub(crate) mod emr_serverless;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"elb-proxy" => services::elb_proxy::supports(operation),
"elementalinference" => services::elementalinference::supports(operation),
"emr" => services::emr::supports(operation),
"emr-containers" => services::emr_containers::supports(operation),
"emr-serverless" => services::emr_serverless::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"elb-proxy" => services::elb_proxy::invoke(context, operation, input).await,
"elementalinference" => services::elementalinference::invoke(context, operation, input).await,
"emr" => services::emr::invoke(context, operation, input).await,
"emr-containers" => services::emr_containers::invoke(context, operation, input).await,
"emr-serverless" => services::emr_serverless::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
