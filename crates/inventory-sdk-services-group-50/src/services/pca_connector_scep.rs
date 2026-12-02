use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "pca_connector_scep/op_list_challenge_metadata.rs"]
mod op_list_challenge_metadata;
#[path = "pca_connector_scep/op_list_connectors.rs"]
mod op_list_connectors;

fn client(context: &Context) -> Result<aws_sdk_pcaconnectorscep::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_pcaconnectorscep::Client>("aws_sdk_pcaconnectorscep", context.max_body_bytes(), || {
        let config = aws_sdk_pcaconnectorscep::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_pcaconnectorscep::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListChallengeMetadata" | "list_challenge_metadata" | "ListConnectors" | "list_connectors")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListChallengeMetadata" | "list_challenge_metadata" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_challenge_metadata::invoke(context, input)); future.await }
        "ListConnectors" | "list_connectors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_connectors::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "pca-connector-scep"))),
    }
}
