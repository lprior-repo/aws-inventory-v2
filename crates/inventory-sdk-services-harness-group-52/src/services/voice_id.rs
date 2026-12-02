use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "voice_id/op_create_domain.rs"]
mod op_create_domain;
#[path = "voice_id/op_create_watchlist.rs"]
mod op_create_watchlist;

fn client(context: &Context) -> Result<aws_sdk_voiceid::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_voiceid::Client>("aws_sdk_voiceid", context.max_body_bytes(), || {
        let config = aws_sdk_voiceid::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_voiceid::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDomain" | "create_domain" | "CreateWatchlist" | "create_watchlist")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDomain" | "create_domain" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_domain::invoke(context, input)); future.await }
        "CreateWatchlist" | "create_watchlist" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_watchlist::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "voice-id"))),
    }
}
