mod services {
pub(crate) mod keyspaces;
pub(crate) mod keyspacesstreams;
pub(crate) mod kinesis;
pub(crate) mod kinesis_analytics_v2;
pub(crate) mod kinesis_video;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"keyspaces" => services::keyspaces::supports(operation),
"keyspacesstreams" => services::keyspacesstreams::supports(operation),
"kinesis" => services::kinesis::supports(operation),
"kinesis-analytics-v2" => services::kinesis_analytics_v2::supports(operation),
"kinesis-video" => services::kinesis_video::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"keyspaces" => services::keyspaces::invoke(context, operation, input).await,
"keyspacesstreams" => services::keyspacesstreams::invoke(context, operation, input).await,
"kinesis" => services::kinesis::invoke(context, operation, input).await,
"kinesis-analytics-v2" => services::kinesis_analytics_v2::invoke(context, operation, input).await,
"kinesis-video" => services::kinesis_video::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
