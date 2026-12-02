use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "frauddetector/op_put_detector.rs"]
mod op_put_detector;

fn client(context: &Context) -> Result<aws_sdk_frauddetector::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_frauddetector::Client>("aws_sdk_frauddetector", context.max_body_bytes(), || {
        let config = aws_sdk_frauddetector::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_frauddetector::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "PutDetector" | "put_detector")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutDetector" | "put_detector" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_detector::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "frauddetector"))),
    }
}
