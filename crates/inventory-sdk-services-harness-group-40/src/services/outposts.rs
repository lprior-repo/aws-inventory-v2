use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "CreateOutpost" | "create_outpost" => true,
        "CreateSite" | "create_site" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateOutpost" | "create_outpost" => op_create_outpost::invoke(context, input).await,
        "CreateSite" | "create_site" => op_create_site::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "outposts"))),
    }
}
