use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "rbin/op_list_rules.rs"]
mod op_list_rules;

fn client(context: &Context) -> Result<aws_sdk_rbin::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rbin::Client>("aws_sdk_rbin", context.max_body_bytes(), || {
        let config = aws_sdk_rbin::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rbin::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListRules" | "list_rules")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListRules" | "list_rules" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_rules::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rbin"))),
    }
}
