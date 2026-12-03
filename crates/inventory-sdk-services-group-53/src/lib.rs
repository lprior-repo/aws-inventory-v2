mod services {
pub(crate) mod ram;
pub(crate) mod rbin;
pub(crate) mod rds;
pub(crate) mod redshift;
pub(crate) mod redshift_serverless;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"ram" => services::ram::supports(operation),
"rbin" => services::rbin::supports(operation),
"rds" => services::rds::supports(operation),
"redshift" => services::redshift::supports(operation),
"redshift-serverless" => services::redshift_serverless::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"ram" => services::ram::invoke(context, operation, input).await,
"rbin" => services::rbin::invoke(context, operation, input).await,
"rds" => services::rds::invoke(context, operation, input).await,
"redshift" => services::redshift::invoke(context, operation, input).await,
"redshift-serverless" => services::redshift_serverless::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
