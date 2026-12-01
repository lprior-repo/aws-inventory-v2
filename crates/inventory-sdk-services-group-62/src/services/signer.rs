use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "signer/op_list_signing_jobs.rs"]
mod op_list_signing_jobs;
#[path = "signer/op_list_signing_profiles.rs"]
mod op_list_signing_profiles;
#[path = "signer/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_signer::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_signer::Client>("aws_sdk_signer", context.max_body_bytes(), || {
        let config = aws_sdk_signer::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_signer::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListSigningJobs" | "list_signing_jobs" => true,
        "ListSigningProfiles" | "list_signing_profiles" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListSigningJobs" | "list_signing_jobs" => op_list_signing_jobs::invoke(context, input).await,
        "ListSigningProfiles" | "list_signing_profiles" => op_list_signing_profiles::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "signer"))),
    }
}
