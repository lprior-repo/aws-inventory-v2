use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "mailmanager/op_create_archive.rs"]
mod op_create_archive;

fn client(context: &Context) -> Result<aws_sdk_mailmanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_mailmanager::Client>("aws_sdk_mailmanager", context.max_body_bytes(), || {
        let config = aws_sdk_mailmanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_mailmanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateArchive" | "create_archive")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateArchive" | "create_archive" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_archive::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "mailmanager"))),
    }
}
