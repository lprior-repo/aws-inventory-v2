mod services {
pub(crate) mod waf;
pub(crate) mod waf_regional;
pub(crate) mod wafv2;
pub(crate) mod wellarchitected;
pub(crate) mod wickr;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"waf" => services::waf::supports(operation),
"waf-regional" => services::waf_regional::supports(operation),
"wafv2" => services::wafv2::supports(operation),
"wellarchitected" => services::wellarchitected::supports(operation),
"wickr" => services::wickr::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"waf" => services::waf::invoke(context, operation, input).await,
"waf-regional" => services::waf_regional::invoke(context, operation, input).await,
"wafv2" => services::wafv2::invoke(context, operation, input).await,
"wellarchitected" => services::wellarchitected::invoke(context, operation, input).await,
"wickr" => services::wickr::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
