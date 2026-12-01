use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "apigatewayv2/op_create_api.rs"]
mod op_create_api;
#[path = "apigatewayv2/op_create_authorizer.rs"]
mod op_create_authorizer;
#[path = "apigatewayv2/op_create_domain_name.rs"]
mod op_create_domain_name;
#[path = "apigatewayv2/op_create_portal.rs"]
mod op_create_portal;
#[path = "apigatewayv2/op_create_portal_product.rs"]
mod op_create_portal_product;
#[path = "apigatewayv2/op_create_route.rs"]
mod op_create_route;
#[path = "apigatewayv2/op_create_vpc_link.rs"]
mod op_create_vpc_link;

fn client(context: &Context) -> Result<aws_sdk_apigatewayv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_apigatewayv2::Client>("aws_sdk_apigatewayv2", context.max_body_bytes(), || {
        let config = aws_sdk_apigatewayv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_apigatewayv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateApi" | "create_api" => true,
        "CreateAuthorizer" | "create_authorizer" => true,
        "CreateDomainName" | "create_domain_name" => true,
        "CreatePortal" | "create_portal" => true,
        "CreatePortalProduct" | "create_portal_product" => true,
        "CreateRoute" | "create_route" => true,
        "CreateVpcLink" | "create_vpc_link" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApi" | "create_api" => op_create_api::invoke(context, input).await,
        "CreateAuthorizer" | "create_authorizer" => op_create_authorizer::invoke(context, input).await,
        "CreateDomainName" | "create_domain_name" => op_create_domain_name::invoke(context, input).await,
        "CreatePortal" | "create_portal" => op_create_portal::invoke(context, input).await,
        "CreatePortalProduct" | "create_portal_product" => op_create_portal_product::invoke(context, input).await,
        "CreateRoute" | "create_route" => op_create_route::invoke(context, input).await,
        "CreateVpcLink" | "create_vpc_link" => op_create_vpc_link::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apigatewayv2"))),
    }
}
