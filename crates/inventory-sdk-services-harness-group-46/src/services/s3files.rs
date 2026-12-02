use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "s3files/op_create_access_point.rs"]
mod op_create_access_point;
#[path = "s3files/op_create_file_system.rs"]
mod op_create_file_system;

fn client(context: &Context) -> Result<aws_sdk_s3files::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3files::Client>("aws_sdk_s3files", context.max_body_bytes(), || {
        let config = aws_sdk_s3files::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_s3files::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateAccessPoint" | "create_access_point" | "CreateFileSystem" | "create_file_system")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAccessPoint" | "create_access_point" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_access_point::invoke(context, input)); future.await }
        "CreateFileSystem" | "create_file_system" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_file_system::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3files"))),
    }
}
