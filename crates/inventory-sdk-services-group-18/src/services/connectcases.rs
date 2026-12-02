use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "connectcases/op_get_domain.rs"]
mod op_get_domain;
#[path = "connectcases/op_list_domains.rs"]
mod op_list_domains;
#[path = "connectcases/op_list_layouts.rs"]
mod op_list_layouts;
#[path = "connectcases/op_list_templates.rs"]
mod op_list_templates;

fn client(context: &Context) -> Result<aws_sdk_connectcases::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_connectcases::Client>("aws_sdk_connectcases", context.max_body_bytes(), || {
        let config = aws_sdk_connectcases::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_connectcases::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetDomain" | "get_domain" | "ListDomains" | "list_domains" | "ListLayouts" | "list_layouts" | "ListTemplates" | "list_templates")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDomain" | "get_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_domain::invoke(context, input)); future.await }
        "ListDomains" | "list_domains" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_domains::invoke(context, input)); future.await }
        "ListLayouts" | "list_layouts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_layouts::invoke(context, input)); future.await }
        "ListTemplates" | "list_templates" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_templates::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connectcases"))),
    }
}
