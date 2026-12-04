mod services {
pub(crate) mod pinpoint_email;
pub(crate) mod pinpoint_sms_voice;
pub(crate) mod pinpoint_sms_voice_v2;
pub(crate) mod pipes;
pub(crate) mod polly;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"pinpoint-email" => services::pinpoint_email::supports(operation),
"pinpoint-sms-voice" => services::pinpoint_sms_voice::supports(operation),
"pinpoint-sms-voice-v2" => services::pinpoint_sms_voice_v2::supports(operation),
"pipes" => services::pipes::supports(operation),
"polly" => services::polly::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"pinpoint-email" => services::pinpoint_email::invoke(context, operation, input).await,
"pinpoint-sms-voice" => services::pinpoint_sms_voice::invoke(context, operation, input).await,
"pinpoint-sms-voice-v2" => services::pinpoint_sms_voice_v2::invoke(context, operation, input).await,
"pipes" => services::pipes::invoke(context, operation, input).await,
"polly" => services::polly::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
