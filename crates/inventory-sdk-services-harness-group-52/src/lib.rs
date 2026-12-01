mod services {
pub(crate) mod transfer;
pub(crate) mod translate;
pub(crate) mod verifiedpermissions;
pub(crate) mod voice_id;
pub(crate) mod vpc_lattice;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"transfer" => services::transfer::supports(operation),
"translate" => services::translate::supports(operation),
"verifiedpermissions" => services::verifiedpermissions::supports(operation),
"voice-id" => services::voice_id::supports(operation),
"vpc-lattice" => services::vpc_lattice::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"transfer" => services::transfer::invoke(context, operation, input).await,
"translate" => services::translate::invoke(context, operation, input).await,
"verifiedpermissions" => services::verifiedpermissions::invoke(context, operation, input).await,
"voice-id" => services::voice_id::invoke(context, operation, input).await,
"vpc-lattice" => services::vpc_lattice::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
