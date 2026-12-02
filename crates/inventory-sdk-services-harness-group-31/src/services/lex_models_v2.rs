use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "BuildBotLocale" | "build_bot_locale" | "CreateBot" | "create_bot" | "CreateBotLocale" | "create_bot_locale" | "CreateBotVersion" | "create_bot_version")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "BuildBotLocale" | "build_bot_locale" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_build_bot_locale::invoke(context, input)); future.await }
        "CreateBot" | "create_bot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_bot::invoke(context, input)); future.await }
        "CreateBotLocale" | "create_bot_locale" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_bot_locale::invoke(context, input)); future.await }
        "CreateBotVersion" | "create_bot_version" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_bot_version::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lex-models-v2"))),
    }
}
