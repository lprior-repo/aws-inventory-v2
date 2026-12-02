use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "ram/op_get_resource_share_invitations.rs"]
mod op_get_resource_share_invitations;
#[path = "ram/op_get_resource_shares.rs"]
mod op_get_resource_shares;
#[path = "ram/op_list_permission_associations.rs"]
mod op_list_permission_associations;
#[path = "ram/op_list_permissions.rs"]
mod op_list_permissions;
#[path = "ram/op_list_replace_permission_associations_work.rs"]
mod op_list_replace_permission_associations_work;
#[path = "ram/op_list_source_associations.rs"]
mod op_list_source_associations;

fn client(context: &Context) -> Result<aws_sdk_ram::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ram::Client>("aws_sdk_ram", context.max_body_bytes(), || {
        let config = aws_sdk_ram::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ram::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "GetResourceShareInvitations" | "get_resource_share_invitations" | "GetResourceShares" | "get_resource_shares" | "ListPermissionAssociations" | "list_permission_associations" | "ListPermissions" | "list_permissions" | "ListReplacePermissionAssociationsWork" | "list_replace_permission_associations_work" | "ListSourceAssociations" | "list_source_associations")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetResourceShareInvitations" | "get_resource_share_invitations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_resource_share_invitations::invoke(context, input)); future.await }
        "GetResourceShares" | "get_resource_shares" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_get_resource_shares::invoke(context, input)); future.await }
        "ListPermissionAssociations" | "list_permission_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_permission_associations::invoke(context, input)); future.await }
        "ListPermissions" | "list_permissions" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_permissions::invoke(context, input)); future.await }
        "ListReplacePermissionAssociationsWork" | "list_replace_permission_associations_work" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_replace_permission_associations_work::invoke(context, input)); future.await }
        "ListSourceAssociations" | "list_source_associations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_source_associations::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ram"))),
    }
}
