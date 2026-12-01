use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "AssociateProfile" | "associate_profile" => true,
        "AssociateResourceToProfile" | "associate_resource_to_profile" => true,
        "CreateProfile" | "create_profile" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "AssociateProfile" | "associate_profile" => op_associate_profile::invoke(context, input).await,
        "AssociateResourceToProfile" | "associate_resource_to_profile" => op_associate_resource_to_profile::invoke(context, input).await,
        "CreateProfile" | "create_profile" => op_create_profile::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53profiles"))),
    }
}
