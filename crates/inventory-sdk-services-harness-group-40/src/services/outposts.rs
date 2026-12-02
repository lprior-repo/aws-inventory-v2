use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "outposts/op_create_outpost.rs"]
mod op_create_outpost;
#[path = "outposts/op_create_site.rs"]
mod op_create_site;

fn client(context: &Context) -> Result<aws_sdk_outposts::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_outposts::Client>("aws_sdk_outposts", context.max_body_bytes(), || {
        let config = aws_sdk_outposts::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_outposts::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateOutpost" | "create_outpost" | "CreateSite" | "create_site")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateOutpost" | "create_outpost" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_outpost::invoke(context, input)); future.await }
        "CreateSite" | "create_site" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_site::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "outposts"))),
    }
}
