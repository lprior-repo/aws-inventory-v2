mod services {
pub(crate) mod ecs;
pub(crate) mod efs;
pub(crate) mod eks;
pub(crate) mod elastic_beanstalk;
pub(crate) mod elastic_load_balancing;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"ecs" => services::ecs::supports(operation),
"efs" => services::efs::supports(operation),
"eks" => services::eks::supports(operation),
"elastic-beanstalk" => services::elastic_beanstalk::supports(operation),
"elastic-load-balancing" => services::elastic_load_balancing::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"ecs" => services::ecs::invoke(context, operation, input).await,
"efs" => services::efs::invoke(context, operation, input).await,
"eks" => services::eks::invoke(context, operation, input).await,
"elastic-beanstalk" => services::elastic_beanstalk::invoke(context, operation, input).await,
"elastic-load-balancing" => services::elastic_load_balancing::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
