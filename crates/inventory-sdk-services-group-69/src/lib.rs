mod services {
pub(crate) mod workspaces;
pub(crate) mod workspaces_instances;
pub(crate) mod workspaces_thin_client;
pub(crate) mod workspaces_web;
pub(crate) mod xray;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"workspaces" => services::workspaces::supports(operation),
"workspaces-instances" => services::workspaces_instances::supports(operation),
"workspaces-thin-client" => services::workspaces_thin_client::supports(operation),
"workspaces-web" => services::workspaces_web::supports(operation),
"xray" => services::xray::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"workspaces" => services::workspaces::invoke(context, operation, input).await,
"workspaces-instances" => services::workspaces_instances::invoke(context, operation, input).await,
"workspaces-thin-client" => services::workspaces_thin_client::invoke(context, operation, input).await,
"workspaces-web" => services::workspaces_web::invoke(context, operation, input).await,
"xray" => services::xray::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
