use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "rolesanywhere/op_list_crls.rs"]
mod op_list_crls;
#[path = "rolesanywhere/op_list_profiles.rs"]
mod op_list_profiles;
#[path = "rolesanywhere/op_list_subjects.rs"]
mod op_list_subjects;
#[path = "rolesanywhere/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;
#[path = "rolesanywhere/op_list_trust_anchors.rs"]
mod op_list_trust_anchors;

fn client(context: &Context) -> Result<aws_sdk_rolesanywhere::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_rolesanywhere::Client>("aws_sdk_rolesanywhere", context.max_body_bytes(), || {
        let config = aws_sdk_rolesanywhere::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_rolesanywhere::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListCrls" | "list_crls" => true,
        "ListProfiles" | "list_profiles" => true,
        "ListSubjects" | "list_subjects" => true,
        "ListTagsForResource" | "list_tags_for_resource" => true,
        "ListTrustAnchors" | "list_trust_anchors" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCrls" | "list_crls" => op_list_crls::invoke(context, input).await,
        "ListProfiles" | "list_profiles" => op_list_profiles::invoke(context, input).await,
        "ListSubjects" | "list_subjects" => op_list_subjects::invoke(context, input).await,
        "ListTagsForResource" | "list_tags_for_resource" => op_list_tags_for_resource::invoke(context, input).await,
        "ListTrustAnchors" | "list_trust_anchors" => op_list_trust_anchors::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rolesanywhere"))),
    }
}
