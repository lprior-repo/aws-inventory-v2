use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "CreateApi" | "create_api" | "CreateAuthorizer" | "create_authorizer" | "CreateDomainName" | "create_domain_name" | "CreatePortal" | "create_portal" | "CreatePortalProduct" | "create_portal_product" | "CreateRoute" | "create_route" | "CreateVpcLink" | "create_vpc_link")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateApi" | "create_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_api::invoke(context, input)); future.await }
        "CreateAuthorizer" | "create_authorizer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_authorizer::invoke(context, input)); future.await }
        "CreateDomainName" | "create_domain_name" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain_name::invoke(context, input)); future.await }
        "CreatePortal" | "create_portal" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_portal::invoke(context, input)); future.await }
        "CreatePortalProduct" | "create_portal_product" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_portal_product::invoke(context, input)); future.await }
        "CreateRoute" | "create_route" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_route::invoke(context, input)); future.await }
        "CreateVpcLink" | "create_vpc_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_vpc_link::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apigatewayv2"))),
    }
}
