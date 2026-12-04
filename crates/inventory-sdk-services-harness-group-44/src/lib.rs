mod services {
pub(crate) mod resiliencehub;
pub(crate) mod resiliencehubv2;
pub(crate) mod resource_explorer_2;
pub(crate) mod resource_groups;
pub(crate) mod rolesanywhere;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"resiliencehub" => services::resiliencehub::supports(operation),
"resiliencehubv2" => services::resiliencehubv2::supports(operation),
"resource-explorer-2" => services::resource_explorer_2::supports(operation),
"resource-groups" => services::resource_groups::supports(operation),
"rolesanywhere" => services::rolesanywhere::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"resiliencehub" => services::resiliencehub::invoke(context, operation, input).await,
"resiliencehubv2" => services::resiliencehubv2::invoke(context, operation, input).await,
"resource-explorer-2" => services::resource_explorer_2::invoke(context, operation, input).await,
"resource-groups" => services::resource_groups::invoke(context, operation, input).await,
"rolesanywhere" => services::rolesanywhere::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
