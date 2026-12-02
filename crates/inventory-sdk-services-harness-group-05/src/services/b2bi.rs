use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "b2bi/op_create_capability.rs"]
mod op_create_capability;
#[path = "b2bi/op_create_partnership.rs"]
mod op_create_partnership;
#[path = "b2bi/op_create_profile.rs"]
mod op_create_profile;
#[path = "b2bi/op_create_transformer.rs"]
mod op_create_transformer;

fn client(context: &Context) -> Result<aws_sdk_b2bi::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_b2bi::Client>("aws_sdk_b2bi", context.max_body_bytes(), || {
        let config = aws_sdk_b2bi::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_b2bi::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateCapability" | "create_capability" | "CreatePartnership" | "create_partnership" | "CreateProfile" | "create_profile" | "CreateTransformer" | "create_transformer")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateCapability" | "create_capability" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_capability::invoke(context, input)); future.await }
        "CreatePartnership" | "create_partnership" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_partnership::invoke(context, input)); future.await }
        "CreateProfile" | "create_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_profile::invoke(context, input)); future.await }
        "CreateTransformer" | "create_transformer" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_transformer::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "b2bi"))),
    }
}
