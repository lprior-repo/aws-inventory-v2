use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "dynamodb/op_create_table.rs"]
mod op_create_table;

fn client(context: &Context) -> Result<aws_sdk_dynamodb::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_dynamodb::Client>("aws_sdk_dynamodb", context.max_body_bytes(), || {
        let config = aws_sdk_dynamodb::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_dynamodb::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateTable" | "create_table")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateTable" | "create_table" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_table::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "dynamodb"))),
    }
}
