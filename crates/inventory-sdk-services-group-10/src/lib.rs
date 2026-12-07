mod services {
pub(crate) mod chatbot;
pub(crate) mod chime_sdk_media_pipelines;
pub(crate) mod chime_sdk_voice;
pub(crate) mod cleanrooms;
pub(crate) mod cleanroomsml;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"chatbot" => services::chatbot::supports(operation),
"chime-sdk-media-pipelines" => services::chime_sdk_media_pipelines::supports(operation),
"chime-sdk-voice" => services::chime_sdk_voice::supports(operation),
"cleanrooms" => services::cleanrooms::supports(operation),
"cleanroomsml" => services::cleanroomsml::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"chatbot" => services::chatbot::invoke(context, operation, input).await,
"chime-sdk-media-pipelines" => services::chime_sdk_media_pipelines::invoke(context, operation, input).await,
"chime-sdk-voice" => services::chime_sdk_voice::invoke(context, operation, input).await,
"cleanrooms" => services::cleanrooms::invoke(context, operation, input).await,
"cleanroomsml" => services::cleanroomsml::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
