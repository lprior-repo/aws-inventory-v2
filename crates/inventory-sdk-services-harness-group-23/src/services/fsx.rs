use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "fsx/op_create_backup.rs"]
mod op_create_backup;
#[path = "fsx/op_create_data_repository_association.rs"]
mod op_create_data_repository_association;
#[path = "fsx/op_create_file_system.rs"]
mod op_create_file_system;

fn client(context: &Context) -> Result<aws_sdk_fsx::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_fsx::Client>("aws_sdk_fsx", context.max_body_bytes(), || {
        let config = aws_sdk_fsx::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_fsx::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateBackup" | "create_backup" | "CreateDataRepositoryAssociation" | "create_data_repository_association" | "CreateFileSystem" | "create_file_system")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateBackup" | "create_backup" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_backup::invoke(context, input)); future.await }
        "CreateDataRepositoryAssociation" | "create_data_repository_association" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_data_repository_association::invoke(context, input)); future.await }
        "CreateFileSystem" | "create_file_system" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_file_system::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "fsx"))),
    }
}
