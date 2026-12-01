mod services {
pub(crate) mod m2;
pub(crate) mod machine_learning;
pub(crate) mod mailmanager;
pub(crate) mod managedblockchain;
pub(crate) mod mediaconnect;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"m2" => services::m2::supports(operation),
"machine-learning" => services::machine_learning::supports(operation),
"mailmanager" => services::mailmanager::supports(operation),
"managedblockchain" => services::managedblockchain::supports(operation),
"mediaconnect" => services::mediaconnect::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"m2" => services::m2::invoke(context, operation, input).await,
"machine-learning" => services::machine_learning::invoke(context, operation, input).await,
"mailmanager" => services::mailmanager::invoke(context, operation, input).await,
"managedblockchain" => services::managedblockchain::invoke(context, operation, input).await,
"mediaconnect" => services::mediaconnect::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
