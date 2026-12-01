use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "datasync/op_create_location_azure_blob.rs"]
mod op_create_location_azure_blob;
#[path = "datasync/op_create_location_s3.rs"]
mod op_create_location_s3;

fn client(context: &Context) -> Result<aws_sdk_datasync::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_datasync::Client>("aws_sdk_datasync", context.max_body_bytes(), || {
        let config = aws_sdk_datasync::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_datasync::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateLocationAzureBlob" | "create_location_azure_blob" => true,
        "CreateLocationS3" | "create_location_s3" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateLocationAzureBlob" | "create_location_azure_blob" => op_create_location_azure_blob::invoke(context, input).await,
        "CreateLocationS3" | "create_location_s3" => op_create_location_s3::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "datasync"))),
    }
}
