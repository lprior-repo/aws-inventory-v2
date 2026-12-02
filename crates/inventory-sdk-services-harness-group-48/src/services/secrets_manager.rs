use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "secrets_manager/op_create_secret.rs"]
mod op_create_secret;

fn client(context: &Context) -> Result<aws_sdk_secretsmanager::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_secretsmanager::Client>("aws_sdk_secretsmanager", context.max_body_bytes(), || {
        let config = aws_sdk_secretsmanager::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_secretsmanager::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateSecret" | "create_secret")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateSecret" | "create_secret" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_secret::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "secrets-manager"))),
    }
}
