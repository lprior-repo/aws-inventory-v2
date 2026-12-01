mod services {
pub(crate) mod drs;
pub(crate) mod dsql;
pub(crate) mod dynamodb;
pub(crate) mod dynamodb_streams;
pub(crate) mod ec2;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"drs" => services::drs::supports(operation),
"dsql" => services::dsql::supports(operation),
"dynamodb" => services::dynamodb::supports(operation),
"dynamodb-streams" => services::dynamodb_streams::supports(operation),
"ec2" => services::ec2::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"drs" => services::drs::invoke(context, operation, input).await,
"dsql" => services::dsql::invoke(context, operation, input).await,
"dynamodb" => services::dynamodb::invoke(context, operation, input).await,
"dynamodb-streams" => services::dynamodb_streams::invoke(context, operation, input).await,
"ec2" => services::ec2::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
