use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "lambda_microvms/op_list_microvm_images.rs"]
mod op_list_microvm_images;
#[path = "lambda_microvms/op_list_microvms.rs"]
mod op_list_microvms;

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
    matches!(operation, "ListMicrovmImages" | "list_microvm_images" | "ListMicrovms" | "list_microvms")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListMicrovmImages" | "list_microvm_images" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_microvm_images::invoke(context, input)); future.await }
        "ListMicrovms" | "list_microvms" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_microvms::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "lambda-microvms"))),
    }
}
