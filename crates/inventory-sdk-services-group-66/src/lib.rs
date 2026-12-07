mod services {
pub(crate) mod verifiedpermissions;
pub(crate) mod vpc_lattice;
pub(crate) mod waf;
pub(crate) mod waf_regional;
pub(crate) mod wafv2;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"verifiedpermissions" => services::verifiedpermissions::supports(operation),
"vpc-lattice" => services::vpc_lattice::supports(operation),
"waf" => services::waf::supports(operation),
"waf-regional" => services::waf_regional::supports(operation),
"wafv2" => services::wafv2::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"verifiedpermissions" => services::verifiedpermissions::invoke(context, operation, input).await,
"vpc-lattice" => services::vpc_lattice::invoke(context, operation, input).await,
"waf" => services::waf::invoke(context, operation, input).await,
"waf-regional" => services::waf_regional::invoke(context, operation, input).await,
"wafv2" => services::wafv2::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
