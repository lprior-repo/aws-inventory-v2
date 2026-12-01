use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "ListBotAliases" | "list_bot_aliases" => true,
        "ListBotVersions" | "list_bot_versions" => true,
        "ListBots" | "list_bots" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListBotAliases" | "list_bot_aliases" => op_list_bot_aliases::invoke(context, input).await,
        "ListBotVersions" | "list_bot_versions" => op_list_bot_versions::invoke(context, input).await,
        "ListBots" | "list_bots" => op_list_bots::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lex-models-v2"))),
    }
}
