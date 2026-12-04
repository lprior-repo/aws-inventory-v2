mod services {
pub(crate) mod s3vectors;
pub(crate) mod sagemaker;
pub(crate) mod savingsplans;
pub(crate) mod scheduler;
pub(crate) mod schemas;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"s3vectors" => services::s3vectors::supports(operation),
"sagemaker" => services::sagemaker::supports(operation),
"savingsplans" => services::savingsplans::supports(operation),
"scheduler" => services::scheduler::supports(operation),
"schemas" => services::schemas::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"s3vectors" => services::s3vectors::invoke(context, operation, input).await,
"sagemaker" => services::sagemaker::invoke(context, operation, input).await,
"savingsplans" => services::savingsplans::invoke(context, operation, input).await,
"scheduler" => services::scheduler::invoke(context, operation, input).await,
"schemas" => services::schemas::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
