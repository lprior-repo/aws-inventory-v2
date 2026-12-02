use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "lambda_microvms/op_create_microvm_image.rs"]
mod op_create_microvm_image;

fn client(context: &Context) -> Result<aws_sdk_lambdamicrovms::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_lambdamicrovms::Client>("aws_sdk_lambdamicrovms", context.max_body_bytes(), || {
        let config = aws_sdk_lambdamicrovms::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_lambdamicrovms::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "CreateMicrovmImage" | "create_microvm_image")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateMicrovmImage" | "create_microvm_image" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_microvm_image::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda-microvms"))),
    }
}
