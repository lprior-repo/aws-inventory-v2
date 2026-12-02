use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "GetOutpost" | "get_outpost" | "GetSite" | "get_site" | "ListOutposts" | "list_outposts" | "ListSites" | "list_sites")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetOutpost" | "get_outpost" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_outpost::invoke(context, input)); future.await }
        "GetSite" | "get_site" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_site::invoke(context, input)); future.await }
        "ListOutposts" | "list_outposts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_outposts::invoke(context, input)); future.await }
        "ListSites" | "list_sites" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_sites::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "outposts"))),
    }
}
