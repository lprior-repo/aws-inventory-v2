use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "migration_hub/op_list_application_states.rs"]
mod op_list_application_states;
#[path = "migration_hub/op_list_progress_update_streams.rs"]
mod op_list_progress_update_streams;

fn client(context: &Context) -> Result<aws_sdk_migrationhub::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_migrationhub::Client>("aws_sdk_migrationhub", context.max_body_bytes(), || {
        let config = aws_sdk_migrationhub::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_migrationhub::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListApplicationStates" | "list_application_states" | "ListProgressUpdateStreams" | "list_progress_update_streams")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListApplicationStates" | "list_application_states" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_application_states::invoke(context, input)); future.await }
        "ListProgressUpdateStreams" | "list_progress_update_streams" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_progress_update_streams::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "migration-hub"))),
    }
}
