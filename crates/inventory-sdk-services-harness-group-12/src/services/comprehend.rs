use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "comprehend/op_create_document_classifier.rs"]
mod op_create_document_classifier;
#[path = "comprehend/op_create_endpoint.rs"]
mod op_create_endpoint;

fn client(context: &Context) -> Result<aws_sdk_comprehend::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_comprehend::Client>("aws_sdk_comprehend", context.max_body_bytes(), || {
        let config = aws_sdk_comprehend::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_comprehend::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateDocumentClassifier" | "create_document_classifier" => true,
        "CreateEndpoint" | "create_endpoint" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateDocumentClassifier" | "create_document_classifier" => op_create_document_classifier::invoke(context, input).await,
        "CreateEndpoint" | "create_endpoint" => op_create_endpoint::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "comprehend"))),
    }
}
