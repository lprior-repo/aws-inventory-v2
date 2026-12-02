use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "migrationhubstrategy/op_start_import_file_task.rs"]
mod op_start_import_file_task;

fn client(context: &Context) -> Result<aws_sdk_migrationhubstrategy::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_migrationhubstrategy::Client>("aws_sdk_migrationhubstrategy", context.max_body_bytes(), || {
        let config = aws_sdk_migrationhubstrategy::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_migrationhubstrategy::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "StartImportFileTask" | "start_import_file_task")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "StartImportFileTask" | "start_import_file_task" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_import_file_task::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migrationhubstrategy"))),
    }
}
