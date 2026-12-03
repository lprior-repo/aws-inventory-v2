mod services {
pub(crate) mod chime_sdk_meetings;
pub(crate) mod chime_sdk_voice;
pub(crate) mod cleanrooms;
pub(crate) mod cleanroomsml;
pub(crate) mod cloud9;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"chime-sdk-meetings" => services::chime_sdk_meetings::supports(operation),
"chime-sdk-voice" => services::chime_sdk_voice::supports(operation),
"cleanrooms" => services::cleanrooms::supports(operation),
"cleanroomsml" => services::cleanroomsml::supports(operation),
"cloud9" => services::cloud9::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"chime-sdk-meetings" => services::chime_sdk_meetings::invoke(context, operation, input).await,
"chime-sdk-voice" => services::chime_sdk_voice::invoke(context, operation, input).await,
"cleanrooms" => services::cleanrooms::invoke(context, operation, input).await,
"cleanroomsml" => services::cleanroomsml::invoke(context, operation, input).await,
"cloud9" => services::cloud9::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
