mod services {
pub(crate) mod lambda_microvms;
pub(crate) mod lambda_web;
pub(crate) mod launch_wizard;
pub(crate) mod lex_models_v2;
pub(crate) mod license_manager;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"lambda-microvms" => services::lambda_microvms::supports(operation),
"lambda-web" => services::lambda_web::supports(operation),
"launch-wizard" => services::launch_wizard::supports(operation),
"lex-models-v2" => services::lex_models_v2::supports(operation),
"license-manager" => services::license_manager::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"lambda-microvms" => services::lambda_microvms::invoke(context, operation, input).await,
"lambda-web" => services::lambda_web::invoke(context, operation, input).await,
"launch-wizard" => services::launch_wizard::invoke(context, operation, input).await,
"lex-models-v2" => services::lex_models_v2::invoke(context, operation, input).await,
"license-manager" => services::license_manager::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
