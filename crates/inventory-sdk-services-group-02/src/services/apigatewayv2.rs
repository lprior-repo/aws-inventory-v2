use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "apigatewayv2/op_get_api.rs"]
mod op_get_api;
#[path = "apigatewayv2/op_get_apis.rs"]
mod op_get_apis;
#[path = "apigatewayv2/op_get_authorizers.rs"]
mod op_get_authorizers;
#[path = "apigatewayv2/op_get_domain_name.rs"]
mod op_get_domain_name;
#[path = "apigatewayv2/op_get_domain_names.rs"]
mod op_get_domain_names;
#[path = "apigatewayv2/op_get_routes.rs"]
mod op_get_routes;
#[path = "apigatewayv2/op_get_vpc_link.rs"]
mod op_get_vpc_link;
#[path = "apigatewayv2/op_get_vpc_links.rs"]
mod op_get_vpc_links;
#[path = "apigatewayv2/op_list_portal_products.rs"]
mod op_list_portal_products;
#[path = "apigatewayv2/op_list_portals.rs"]
mod op_list_portals;
#[path = "apigatewayv2/op_list_product_pages.rs"]
mod op_list_product_pages;
#[path = "apigatewayv2/op_list_product_rest_endpoint_pages.rs"]
mod op_list_product_rest_endpoint_pages;
#[path = "apigatewayv2/op_list_routing_rules.rs"]
mod op_list_routing_rules;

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
    matches!(operation, "GetApi" | "get_api" | "GetApis" | "get_apis" | "GetAuthorizers" | "get_authorizers" | "GetDomainName" | "get_domain_name" | "GetDomainNames" | "get_domain_names" | "GetRoutes" | "get_routes" | "GetVpcLink" | "get_vpc_link" | "GetVpcLinks" | "get_vpc_links" | "ListPortalProducts" | "list_portal_products" | "ListPortals" | "list_portals" | "ListProductPages" | "list_product_pages" | "ListProductRestEndpointPages" | "list_product_rest_endpoint_pages" | "ListRoutingRules" | "list_routing_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApi" | "get_api" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_api::invoke(context, input)); future.await }
        "GetApis" | "get_apis" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_apis::invoke(context, input)); future.await }
        "GetAuthorizers" | "get_authorizers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_authorizers::invoke(context, input)); future.await }
        "GetDomainName" | "get_domain_name" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain_name::invoke(context, input)); future.await }
        "GetDomainNames" | "get_domain_names" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain_names::invoke(context, input)); future.await }
        "GetRoutes" | "get_routes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_routes::invoke(context, input)); future.await }
        "GetVpcLink" | "get_vpc_link" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_vpc_link::invoke(context, input)); future.await }
        "GetVpcLinks" | "get_vpc_links" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_vpc_links::invoke(context, input)); future.await }
        "ListPortalProducts" | "list_portal_products" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_portal_products::invoke(context, input)); future.await }
        "ListPortals" | "list_portals" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_portals::invoke(context, input)); future.await }
        "ListProductPages" | "list_product_pages" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_product_pages::invoke(context, input)); future.await }
        "ListProductRestEndpointPages" | "list_product_rest_endpoint_pages" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_product_rest_endpoint_pages::invoke(context, input)); future.await }
        "ListRoutingRules" | "list_routing_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_routing_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apigatewayv2"))),
    }
}
