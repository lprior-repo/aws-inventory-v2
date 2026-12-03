mod services {
pub(crate) mod cleanroomsml;
pub(crate) mod cloud9;
pub(crate) mod clouddirectory;
pub(crate) mod cloudextensions;
pub(crate) mod cloudformation;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"cleanroomsml" => services::cleanroomsml::supports(operation),
"cloud9" => services::cloud9::supports(operation),
"clouddirectory" => services::clouddirectory::supports(operation),
"cloudextensions" => services::cloudextensions::supports(operation),
"cloudformation" => services::cloudformation::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"cleanroomsml" => services::cleanroomsml::invoke(context, operation, input).await,
"cloud9" => services::cloud9::invoke(context, operation, input).await,
"clouddirectory" => services::clouddirectory::invoke(context, operation, input).await,
"cloudextensions" => services::cloudextensions::invoke(context, operation, input).await,
"cloudformation" => services::cloudformation::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
