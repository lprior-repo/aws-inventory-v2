mod services {
pub(crate) mod rekognition;
pub(crate) mod repostspace;
pub(crate) mod resiliencehub;
pub(crate) mod resiliencehubv2;
pub(crate) mod resource_explorer_2;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"rekognition" => services::rekognition::supports(operation),
"repostspace" => services::repostspace::supports(operation),
"resiliencehub" => services::resiliencehub::supports(operation),
"resiliencehubv2" => services::resiliencehubv2::supports(operation),
"resource-explorer-2" => services::resource_explorer_2::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"rekognition" => services::rekognition::invoke(context, operation, input).await,
"repostspace" => services::repostspace::invoke(context, operation, input).await,
"resiliencehub" => services::resiliencehub::invoke(context, operation, input).await,
"resiliencehubv2" => services::resiliencehubv2::invoke(context, operation, input).await,
"resource-explorer-2" => services::resource_explorer_2::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
