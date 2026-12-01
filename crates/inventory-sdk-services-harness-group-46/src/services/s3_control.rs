use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "s3_control/op_create_access_grant.rs"]
mod op_create_access_grant;
#[path = "s3_control/op_create_access_grants_instance.rs"]
mod op_create_access_grants_instance;
#[path = "s3_control/op_create_access_grants_location.rs"]
mod op_create_access_grants_location;
#[path = "s3_control/op_create_job.rs"]
mod op_create_job;
#[path = "s3_control/op_put_storage_lens_configuration.rs"]
mod op_put_storage_lens_configuration;

fn client(context: &Context) -> Result<aws_sdk_s3control::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_s3control::Client>("aws_sdk_s3control", context.max_body_bytes(), || {
        let config = aws_sdk_s3control::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_s3control::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "CreateAccessGrant" | "create_access_grant" => true,
        "CreateAccessGrantsInstance" | "create_access_grants_instance" => true,
        "CreateAccessGrantsLocation" | "create_access_grants_location" => true,
        "CreateJob" | "create_job" => true,
        "PutStorageLensConfiguration" | "put_storage_lens_configuration" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "CreateAccessGrant" | "create_access_grant" => op_create_access_grant::invoke(context, input).await,
        "CreateAccessGrantsInstance" | "create_access_grants_instance" => op_create_access_grants_instance::invoke(context, input).await,
        "CreateAccessGrantsLocation" | "create_access_grants_location" => op_create_access_grants_location::invoke(context, input).await,
        "CreateJob" | "create_job" => op_create_job::invoke(context, input).await,
        "PutStorageLensConfiguration" | "put_storage_lens_configuration" => op_put_storage_lens_configuration::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "s3-control"))),
    }
}
