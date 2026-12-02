use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "shield/op_list_attacks.rs"]
mod op_list_attacks;
#[path = "shield/op_list_protection_groups.rs"]
mod op_list_protection_groups;
#[path = "shield/op_list_protections.rs"]
mod op_list_protections;
#[path = "shield/op_list_tags_for_resource.rs"]
mod op_list_tags_for_resource;

fn client(context: &Context) -> Result<aws_sdk_shield::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_shield::Client>("aws_sdk_shield", context.max_body_bytes(), || {
        let config = aws_sdk_shield::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_shield::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAttacks" | "list_attacks" | "ListProtectionGroups" | "list_protection_groups" | "ListProtections" | "list_protections" | "ListTagsForResource" | "list_tags_for_resource")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAttacks" | "list_attacks" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_attacks::invoke(context, input)); future.await }
        "ListProtectionGroups" | "list_protection_groups" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_protection_groups::invoke(context, input)); future.await }
        "ListProtections" | "list_protections" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_protections::invoke(context, input)); future.await }
        "ListTagsForResource" | "list_tags_for_resource" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_tags_for_resource::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "shield"))),
    }
}
