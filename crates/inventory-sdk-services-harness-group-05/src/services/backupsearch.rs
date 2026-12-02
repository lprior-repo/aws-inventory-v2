use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "backupsearch/op_start_search_job.rs"]
mod op_start_search_job;

fn client(context: &Context) -> Result<aws_sdk_backupsearch::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_backupsearch::Client>("aws_sdk_backupsearch", context.max_body_bytes(), || {
        let config = aws_sdk_backupsearch::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_backupsearch::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "StartSearchJob" | "start_search_job")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "StartSearchJob" | "start_search_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_search_job::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "backupsearch"))),
    }
}
