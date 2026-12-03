mod services {
pub(crate) mod lambda_core;
pub(crate) mod lambda_microvms;
pub(crate) mod launch_wizard;
pub(crate) mod lex_model_building_service;
pub(crate) mod lex_models_v2;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"lambda-core" => services::lambda_core::supports(operation),
"lambda-microvms" => services::lambda_microvms::supports(operation),
"launch-wizard" => services::launch_wizard::supports(operation),
"lex-model-building-service" => services::lex_model_building_service::supports(operation),
"lex-models-v2" => services::lex_models_v2::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"lambda-core" => services::lambda_core::invoke(context, operation, input).await,
"lambda-microvms" => services::lambda_microvms::invoke(context, operation, input).await,
"launch-wizard" => services::launch_wizard::invoke(context, operation, input).await,
"lex-model-building-service" => services::lex_model_building_service::invoke(context, operation, input).await,
"lex-models-v2" => services::lex_models_v2::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
