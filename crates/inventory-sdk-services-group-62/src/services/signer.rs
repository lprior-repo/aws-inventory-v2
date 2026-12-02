use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListSigningJobs" | "list_signing_jobs" | "ListSigningProfiles" | "list_signing_profiles" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListSigningJobs" | "list_signing_jobs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_signing_jobs::invoke(context, input)); future.await }
        "ListSigningProfiles" | "list_signing_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_signing_profiles::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "signer"))),
    }
}
