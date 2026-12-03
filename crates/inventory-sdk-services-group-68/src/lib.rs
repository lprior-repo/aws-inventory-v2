mod services {
pub(crate) mod wafv2;
pub(crate) mod wellarchitected;
pub(crate) mod wickr;
pub(crate) mod wisdom;
pub(crate) mod workmail;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"wafv2" => services::wafv2::supports(operation),
"wellarchitected" => services::wellarchitected::supports(operation),
"wickr" => services::wickr::supports(operation),
"wisdom" => services::wisdom::supports(operation),
"workmail" => services::workmail::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"wafv2" => services::wafv2::invoke(context, operation, input).await,
"wellarchitected" => services::wellarchitected::invoke(context, operation, input).await,
"wickr" => services::wickr::invoke(context, operation, input).await,
"wisdom" => services::wisdom::invoke(context, operation, input).await,
"workmail" => services::workmail::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
