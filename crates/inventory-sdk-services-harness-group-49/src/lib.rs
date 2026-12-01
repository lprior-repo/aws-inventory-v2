mod services {
pub(crate) mod sesv2;
pub(crate) mod sfn;
pub(crate) mod signer;
pub(crate) mod snowball;
pub(crate) mod sns;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"sesv2" => services::sesv2::supports(operation),
"sfn" => services::sfn::supports(operation),
"signer" => services::signer::supports(operation),
"snowball" => services::snowball::supports(operation),
"sns" => services::sns::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"sesv2" => services::sesv2::invoke(context, operation, input).await,
"sfn" => services::sfn::invoke(context, operation, input).await,
"signer" => services::signer::invoke(context, operation, input).await,
"snowball" => services::snowball::invoke(context, operation, input).await,
"sns" => services::sns::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
