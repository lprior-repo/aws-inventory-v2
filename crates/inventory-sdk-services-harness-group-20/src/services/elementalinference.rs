use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "elementalinference/op_create_dictionary.rs"]
mod op_create_dictionary;
#[path = "elementalinference/op_create_feed.rs"]
mod op_create_feed;

fn client(context: &Context) -> Result<aws_sdk_elementalinference::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_elementalinference::Client>("aws_sdk_elementalinference", context.max_body_bytes(), || {
        let config = aws_sdk_elementalinference::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_elementalinference::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateDictionary" | "create_dictionary" | "CreateFeed" | "create_feed")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDictionary" | "create_dictionary" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_dictionary::invoke(context, input)); future.await }
        "CreateFeed" | "create_feed" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_feed::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "elementalinference"))),
    }
}
