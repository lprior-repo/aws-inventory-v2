use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "outposts/op_get_outpost.rs"]
mod op_get_outpost;
#[path = "outposts/op_get_site.rs"]
mod op_get_site;
#[path = "outposts/op_list_outposts.rs"]
mod op_list_outposts;
#[path = "outposts/op_list_sites.rs"]
mod op_list_sites;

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
        "GetOutpost" | "get_outpost" => true,
        "GetSite" | "get_site" => true,
        "ListOutposts" | "list_outposts" => true,
        "ListSites" | "list_sites" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetOutpost" | "get_outpost" => op_get_outpost::invoke(context, input).await,
        "GetSite" | "get_site" => op_get_site::invoke(context, input).await,
        "ListOutposts" | "list_outposts" => op_list_outposts::invoke(context, input).await,
        "ListSites" | "list_sites" => op_list_sites::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "outposts"))),
    }
}
