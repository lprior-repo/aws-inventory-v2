use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "lex_model_building_service/op_put_bot.rs"]
mod op_put_bot;

fn client(context: &Context) -> Result<aws_sdk_lexmodelbuilding::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lexmodelbuilding::Client>("aws_sdk_lexmodelbuilding", context.max_body_bytes(), || {
        let config = aws_sdk_lexmodelbuilding::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lexmodelbuilding::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "PutBot" | "put_bot")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutBot" | "put_bot" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_bot::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lex-model-building-service"))),
    }
}
