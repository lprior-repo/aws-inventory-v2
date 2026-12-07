mod services {
pub(crate) mod wellarchitected;
pub(crate) mod wickr;
pub(crate) mod wisdom;
pub(crate) mod workmail;
pub(crate) mod workspaces;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"wellarchitected" => services::wellarchitected::supports(operation),
"wickr" => services::wickr::supports(operation),
"wisdom" => services::wisdom::supports(operation),
"workmail" => services::workmail::supports(operation),
"workspaces" => services::workspaces::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"wellarchitected" => services::wellarchitected::invoke(context, operation, input).await,
"wickr" => services::wickr::invoke(context, operation, input).await,
"wisdom" => services::wisdom::invoke(context, operation, input).await,
"workmail" => services::workmail::invoke(context, operation, input).await,
"workspaces" => services::workspaces::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
