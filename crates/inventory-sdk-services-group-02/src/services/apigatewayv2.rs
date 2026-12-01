use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetApi" | "get_api" => true,
        "GetApis" | "get_apis" => true,
        "GetAuthorizers" | "get_authorizers" => true,
        "GetDomainName" | "get_domain_name" => true,
        "GetDomainNames" | "get_domain_names" => true,
        "GetRoutes" | "get_routes" => true,
        "GetVpcLink" | "get_vpc_link" => true,
        "GetVpcLinks" | "get_vpc_links" => true,
        "ListPortalProducts" | "list_portal_products" => true,
        "ListPortals" | "list_portals" => true,
        "ListProductPages" | "list_product_pages" => true,
        "ListProductRestEndpointPages" | "list_product_rest_endpoint_pages" => true,
        "ListRoutingRules" | "list_routing_rules" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetApi" | "get_api" => op_get_api::invoke(context, input).await,
        "GetApis" | "get_apis" => op_get_apis::invoke(context, input).await,
        "GetAuthorizers" | "get_authorizers" => op_get_authorizers::invoke(context, input).await,
        "GetDomainName" | "get_domain_name" => op_get_domain_name::invoke(context, input).await,
        "GetDomainNames" | "get_domain_names" => op_get_domain_names::invoke(context, input).await,
        "GetRoutes" | "get_routes" => op_get_routes::invoke(context, input).await,
        "GetVpcLink" | "get_vpc_link" => op_get_vpc_link::invoke(context, input).await,
        "GetVpcLinks" | "get_vpc_links" => op_get_vpc_links::invoke(context, input).await,
        "ListPortalProducts" | "list_portal_products" => op_list_portal_products::invoke(context, input).await,
        "ListPortals" | "list_portals" => op_list_portals::invoke(context, input).await,
        "ListProductPages" | "list_product_pages" => op_list_product_pages::invoke(context, input).await,
        "ListProductRestEndpointPages" | "list_product_rest_endpoint_pages" => op_list_product_rest_endpoint_pages::invoke(context, input).await,
        "ListRoutingRules" | "list_routing_rules" => op_list_routing_rules::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apigatewayv2"))),
    }
}
