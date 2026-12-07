mod services {
pub(crate) mod kinesis_video;
pub(crate) mod kms;
pub(crate) mod lakeformation;
pub(crate) mod lambda;
pub(crate) mod lambda_core;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"kinesis-video" => services::kinesis_video::supports(operation),
"kms" => services::kms::supports(operation),
"lakeformation" => services::lakeformation::supports(operation),
"lambda" => services::lambda::supports(operation),
"lambda-core" => services::lambda_core::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"kinesis-video" => services::kinesis_video::invoke(context, operation, input).await,
"kms" => services::kms::invoke(context, operation, input).await,
"lakeformation" => services::lakeformation::invoke(context, operation, input).await,
"lambda" => services::lambda::invoke(context, operation, input).await,
"lambda-core" => services::lambda_core::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
