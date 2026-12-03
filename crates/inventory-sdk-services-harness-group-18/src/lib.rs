mod services {
pub(crate) mod dsql;
pub(crate) mod dynamodb;
pub(crate) mod ec2;
pub(crate) mod ecr;
pub(crate) mod ecr_public;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"dsql" => services::dsql::supports(operation),
"dynamodb" => services::dynamodb::supports(operation),
"ec2" => services::ec2::supports(operation),
"ecr" => services::ecr::supports(operation),
"ecr-public" => services::ecr_public::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"dsql" => services::dsql::invoke(context, operation, input).await,
"dynamodb" => services::dynamodb::invoke(context, operation, input).await,
"ec2" => services::ec2::invoke(context, operation, input).await,
"ecr" => services::ecr::invoke(context, operation, input).await,
"ecr-public" => services::ecr_public::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
