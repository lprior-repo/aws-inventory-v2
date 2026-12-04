mod services {
pub(crate) mod kinesis_analytics_v2;
pub(crate) mod kinesis_video;
pub(crate) mod kms;
pub(crate) mod lakeformation;
pub(crate) mod lambda;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"kinesis-analytics-v2" => services::kinesis_analytics_v2::supports(operation),
"kinesis-video" => services::kinesis_video::supports(operation),
"kms" => services::kms::supports(operation),
"lakeformation" => services::lakeformation::supports(operation),
"lambda" => services::lambda::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"kinesis-analytics-v2" => services::kinesis_analytics_v2::invoke(context, operation, input).await,
"kinesis-video" => services::kinesis_video::invoke(context, operation, input).await,
"kms" => services::kms::invoke(context, operation, input).await,
"lakeformation" => services::lakeformation::invoke(context, operation, input).await,
"lambda" => services::lambda::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
