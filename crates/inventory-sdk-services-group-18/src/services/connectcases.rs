use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetDomain" | "get_domain" => true,
        "ListDomains" | "list_domains" => true,
        "ListLayouts" | "list_layouts" => true,
        "ListTemplates" | "list_templates" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetDomain" | "get_domain" => op_get_domain::invoke(context, input).await,
        "ListDomains" | "list_domains" => op_list_domains::invoke(context, input).await,
        "ListLayouts" | "list_layouts" => op_list_layouts::invoke(context, input).await,
        "ListTemplates" | "list_templates" => op_list_templates::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connectcases"))),
    }
}
