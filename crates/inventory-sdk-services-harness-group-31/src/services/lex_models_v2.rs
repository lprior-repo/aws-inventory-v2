use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "lex_models_v2/op_build_bot_locale.rs"]
mod op_build_bot_locale;
#[path = "lex_models_v2/op_create_bot.rs"]
mod op_create_bot;
#[path = "lex_models_v2/op_create_bot_locale.rs"]
mod op_create_bot_locale;
#[path = "lex_models_v2/op_create_bot_version.rs"]
mod op_create_bot_version;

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
        "BuildBotLocale" | "build_bot_locale" => true,
        "CreateBot" | "create_bot" => true,
        "CreateBotLocale" | "create_bot_locale" => true,
        "CreateBotVersion" | "create_bot_version" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "BuildBotLocale" | "build_bot_locale" => op_build_bot_locale::invoke(context, input).await,
        "CreateBot" | "create_bot" => op_create_bot::invoke(context, input).await,
        "CreateBotLocale" | "create_bot_locale" => op_create_bot_locale::invoke(context, input).await,
        "CreateBotVersion" | "create_bot_version" => op_create_bot_version::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lex-models-v2"))),
    }
}
