use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "connectcases/op_create_domain.rs"]
mod op_create_domain;
#[path = "connectcases/op_create_layout.rs"]
mod op_create_layout;
#[path = "connectcases/op_create_template.rs"]
mod op_create_template;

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
    matches!(operation, "CreateDomain" | "create_domain" | "CreateLayout" | "create_layout" | "CreateTemplate" | "create_template")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDomain" | "create_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain::invoke(context, input)); future.await }
        "CreateLayout" | "create_layout" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_layout::invoke(context, input)); future.await }
        "CreateTemplate" | "create_template" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_template::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connectcases"))),
    }
}
