use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "connect/op_create_contact_flow.rs"]
mod op_create_contact_flow;
#[path = "connect/op_create_instance.rs"]
mod op_create_instance;

fn client(context: &Context) -> Result<aws_sdk_connect::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_connect::Client>("aws_sdk_connect", context.max_body_bytes(), || {
        let config = aws_sdk_connect::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_connect::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateContactFlow" | "create_contact_flow" | "CreateInstance" | "create_instance")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateContactFlow" | "create_contact_flow" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_contact_flow::invoke(context, input)); future.await }
        "CreateInstance" | "create_instance" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_instance::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "connect"))),
    }
}
