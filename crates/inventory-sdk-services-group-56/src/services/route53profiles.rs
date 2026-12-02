use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListProfileAssociations" | "list_profile_associations" | "ListProfileResourceAssociations" | "list_profile_resource_associations" | "ListProfiles" | "list_profiles" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListProfileAssociations" | "list_profile_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profile_associations::invoke(context, input)); future.await }
        "ListProfileResourceAssociations" | "list_profile_resource_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profile_resource_associations::invoke(context, input)); future.await }
        "ListProfiles" | "list_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profiles::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "route53profiles"))),
    }
}
