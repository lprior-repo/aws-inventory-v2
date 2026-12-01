mod services {
pub(crate) mod ecr;
pub(crate) mod ecr_public;
pub(crate) mod ecs;
pub(crate) mod efs;
pub(crate) mod eks;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"ecr" => services::ecr::supports(operation),
"ecr-public" => services::ecr_public::supports(operation),
"ecs" => services::ecs::supports(operation),
"efs" => services::efs::supports(operation),
"eks" => services::eks::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"ecr" => services::ecr::invoke(context, operation, input).await,
"ecr-public" => services::ecr_public::invoke(context, operation, input).await,
"ecs" => services::ecs::invoke(context, operation, input).await,
"efs" => services::efs::invoke(context, operation, input).await,
"eks" => services::eks::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
