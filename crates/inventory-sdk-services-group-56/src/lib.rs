mod services {
pub(crate) mod rum;
pub(crate) mod s3;
pub(crate) mod s3_control;
pub(crate) mod s3files;
pub(crate) mod s3outposts;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"rum" => services::rum::supports(operation),
"s3" => services::s3::supports(operation),
"s3-control" => services::s3_control::supports(operation),
"s3files" => services::s3files::supports(operation),
"s3outposts" => services::s3outposts::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"rum" => services::rum::invoke(context, operation, input).await,
"s3" => services::s3::invoke(context, operation, input).await,
"s3-control" => services::s3_control::invoke(context, operation, input).await,
"s3files" => services::s3files::invoke(context, operation, input).await,
"s3outposts" => services::s3outposts::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
