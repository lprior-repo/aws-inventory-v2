use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "apiportal/op_get_product.rs"]
mod op_get_product;
#[path = "apiportal/op_list_managed_apis.rs"]
mod op_list_managed_apis;
#[path = "apiportal/op_list_portals.rs"]
mod op_list_portals;
#[path = "apiportal/op_list_products.rs"]
mod op_list_products;

fn client(context: &Context) -> Result<aws_sdk_apiportal::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_apiportal::Client>("aws_sdk_apiportal", context.max_body_bytes(), || {
        let config = aws_sdk_apiportal::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_apiportal::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "GetProduct" | "get_product" => true,
        "ListManagedApis" | "list_managed_apis" => true,
        "ListPortals" | "list_portals" => true,
        "ListProducts" | "list_products" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetProduct" | "get_product" => op_get_product::invoke(context, input).await,
        "ListManagedApis" | "list_managed_apis" => op_list_managed_apis::invoke(context, input).await,
        "ListPortals" | "list_portals" => op_list_portals::invoke(context, input).await,
        "ListProducts" | "list_products" => op_list_products::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apiportal"))),
    }
}
