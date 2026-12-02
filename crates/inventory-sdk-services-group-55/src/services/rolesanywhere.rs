use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListCrls" | "list_crls" | "ListProfiles" | "list_profiles" | "ListSubjects" | "list_subjects" | "ListTagsForResource" | "list_tags_for_resource" | "ListTrustAnchors" | "list_trust_anchors")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListCrls" | "list_crls" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_crls::invoke(context, input)); future.await }
        "ListProfiles" | "list_profiles" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_profiles::invoke(context, input)); future.await }
        "ListSubjects" | "list_subjects" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_subjects::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        "ListTrustAnchors" | "list_trust_anchors" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trust_anchors::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "rolesanywhere"))),
    }
}
