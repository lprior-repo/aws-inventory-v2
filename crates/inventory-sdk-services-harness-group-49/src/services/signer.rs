use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

#[path = "signer/op_put_signing_profile.rs"]
mod op_put_signing_profile;
#[path = "signer/op_start_signing_job.rs"]
mod op_start_signing_job;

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
    matches!(operation, "PutSigningProfile" | "put_signing_profile" | "StartSigningJob" | "start_signing_job")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "PutSigningProfile" | "put_signing_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_put_signing_profile::invoke(context, input)); future.await }
        "StartSigningJob" | "start_signing_job" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_start_signing_job::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "signer"))),
    }
}
