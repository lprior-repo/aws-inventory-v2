use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "route53profiles/op_list_profile_associations.rs"]
mod op_list_profile_associations;
#[path = "route53profiles/op_list_profile_resource_associations.rs"]
mod op_list_profile_resource_associations;
#[path = "route53profiles/op_list_profiles.rs"]
mod op_list_profiles;
#[path = "route53profiles/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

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
        "ListProfileAssociations" | "list_profile_associations" => true,
        "ListProfileResourceAssociations" | "list_profile_resource_associations" => true,
        "ListProfiles" | "list_profiles" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListProfileAssociations" | "list_profile_associations" => op_list_profile_associations::invoke(context, input).await,
        "ListProfileResourceAssociations" | "list_profile_resource_associations" => op_list_profile_resource_associations::invoke(context, input).await,
        "ListProfiles" | "list_profiles" => op_list_profiles::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53profiles"))),
    }
}
