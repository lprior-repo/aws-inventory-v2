mod services {
pub(crate) mod s3tables;
pub(crate) mod s3vectors;
pub(crate) mod sagemaker;
pub(crate) mod sagemaker_geospatial;
pub(crate) mod savingsplans;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"s3tables" => services::s3tables::supports(operation),
"s3vectors" => services::s3vectors::supports(operation),
"sagemaker" => services::sagemaker::supports(operation),
"sagemaker-geospatial" => services::sagemaker_geospatial::supports(operation),
"savingsplans" => services::savingsplans::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"s3tables" => services::s3tables::invoke(context, operation, input).await,
"s3vectors" => services::s3vectors::invoke(context, operation, input).await,
"sagemaker" => services::sagemaker::invoke(context, operation, input).await,
"sagemaker-geospatial" => services::sagemaker_geospatial::invoke(context, operation, input).await,
"savingsplans" => services::savingsplans::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
