use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "lex_models_v2/op_list_bot_aliases.rs"]
mod op_list_bot_aliases;
#[path = "lex_models_v2/op_list_bot_versions.rs"]
mod op_list_bot_versions;
#[path = "lex_models_v2/op_list_bots.rs"]
mod op_list_bots;

fn client(context: &Context) -> Result<aws_sdk_lexmodelsv2::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lexmodelsv2::Client>("aws_sdk_lexmodelsv2", context.max_body_bytes(), || {
        let config = aws_sdk_lexmodelsv2::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lexmodelsv2::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListBotAliases" | "list_bot_aliases" | "ListBotVersions" | "list_bot_versions" | "ListBots" | "list_bots")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBotAliases" | "list_bot_aliases" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bot_aliases::invoke(context, input)); future.await }
        "ListBotVersions" | "list_bot_versions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bot_versions::invoke(context, input)); future.await }
        "ListBots" | "list_bots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_bots::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lex-models-v2"))),
    }
}
