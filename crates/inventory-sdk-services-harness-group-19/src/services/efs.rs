use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "efs/op_create_file_system.rs"]
mod op_create_file_system;

fn client(context: &Context) -> Result<aws_sdk_efs::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_efs::Client>("aws_sdk_efs", context.max_body_bytes(), || {
        let config = aws_sdk_efs::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_efs::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateFileSystem" | "create_file_system")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateFileSystem" | "create_file_system" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_file_system::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "efs"))),
    }
}
