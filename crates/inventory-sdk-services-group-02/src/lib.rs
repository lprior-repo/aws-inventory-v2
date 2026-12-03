mod services {
pub(crate) mod api_gateway;
pub(crate) mod apigatewayv2;
pub(crate) mod apiportal;
pub(crate) mod app_mesh;
pub(crate) mod appconfig;
}
use inventory_sdk_runtime::{Context, Page, SdkServiceError};
use inventory_core::record::Value;

pub fn supports(service: &str, operation: &str) -> bool {
    match service {
"api-gateway" => services::api_gateway::supports(operation),
"apigatewayv2" => services::apigatewayv2::supports(operation),
"apiportal" => services::apiportal::supports(operation),
"app-mesh" => services::app_mesh::supports(operation),
"appconfig" => services::appconfig::supports(operation),
        _ => false,
    }
}

pub async fn invoke(context: &Context, service: &str, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match service {
"api-gateway" => services::api_gateway::invoke(context, operation, input).await,
"apigatewayv2" => services::apigatewayv2::invoke(context, operation, input).await,
"apiportal" => services::apiportal::invoke(context, operation, input).await,
"app-mesh" => services::app_mesh::invoke(context, operation, input).await,
"appconfig" => services::appconfig::invoke(context, operation, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported AWS SDK service {service}"))),
    }
}
