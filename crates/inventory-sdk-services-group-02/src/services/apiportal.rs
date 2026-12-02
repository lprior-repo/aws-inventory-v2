use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetProduct" | "get_product" | "ListManagedApis" | "list_managed_apis" | "ListPortals" | "list_portals" | "ListProducts" | "list_products")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetProduct" | "get_product" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_product::invoke(context, input)); future.await }
        "ListManagedApis" | "list_managed_apis" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_managed_apis::invoke(context, input)); future.await }
        "ListPortals" | "list_portals" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_portals::invoke(context, input)); future.await }
        "ListProducts" | "list_products" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_products::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "apiportal"))),
    }
}
