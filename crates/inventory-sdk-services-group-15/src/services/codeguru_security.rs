use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "codeguru_security/op_list_scans.rs"]
mod op_list_scans;

fn client(context: &Context) -> Result<aws_sdk_codegurusecurity::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_codegurusecurity::Client>("aws_sdk_codegurusecurity", context.max_body_bytes(), || {
        let config = aws_sdk_codegurusecurity::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_codegurusecurity::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListScans" | "list_scans")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListScans" | "list_scans" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_scans::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "codeguru-security"))),
    }
}
