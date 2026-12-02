use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "route53profiles/op_associate_profile.rs"]
mod op_associate_profile;
#[path = "route53profiles/op_associate_resource_to_profile.rs"]
mod op_associate_resource_to_profile;
#[path = "route53profiles/op_create_profile.rs"]
mod op_create_profile;

fn client(context: &Context) -> Result<aws_sdk_route53profiles::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_route53profiles::Client>("aws_sdk_route53profiles", context.max_body_bytes(), || {
        let config = aws_sdk_route53profiles::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_route53profiles::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "AssociateProfile" | "associate_profile" | "AssociateResourceToProfile" | "associate_resource_to_profile" | "CreateProfile" | "create_profile")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AssociateProfile" | "associate_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_associate_profile::invoke(context, input)); future.await }
        "AssociateResourceToProfile" | "associate_resource_to_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_associate_resource_to_profile::invoke(context, input)); future.await }
        "CreateProfile" | "create_profile" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_create_profile::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53profiles"))),
    }
}
