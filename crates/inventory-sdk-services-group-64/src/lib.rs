mod services {
pub(crate) mod support_app;
pub(crate) mod swf;
pub(crate) mod synthetics;
pub(crate) mod textract;
pub(crate) mod timestream_influxdb;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"support-app" => services::support_app::supports(operation),
"swf" => services::swf::supports(operation),
"synthetics" => services::synthetics::supports(operation),
"textract" => services::textract::supports(operation),
"timestream-influxdb" => services::timestream_influxdb::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"support-app" => services::support_app::invoke(context, operation, input).await,
"swf" => services::swf::invoke(context, operation, input).await,
"synthetics" => services::synthetics::invoke(context, operation, input).await,
"textract" => services::textract::invoke(context, operation, input).await,
"timestream-influxdb" => services::timestream_influxdb::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
