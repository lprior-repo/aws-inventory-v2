use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "GetResourceShareInvitations" | "get_resource_share_invitations" => true,
        "GetResourceShares" | "get_resource_shares" => true,
        "ListPermissionAssociations" | "list_permission_associations" => true,
        "ListPermissions" | "list_permissions" => true,
        "ListReplacePermissionAssociationsWork" | "list_replace_permission_associations_work" => true,
        "ListSourceAssociations" | "list_source_associations" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "GetResourceShareInvitations" | "get_resource_share_invitations" => op_get_resource_share_invitations::invoke(context, input).await,
        "GetResourceShares" | "get_resource_shares" => op_get_resource_shares::invoke(context, input).await,
        "ListPermissionAssociations" | "list_permission_associations" => op_list_permission_associations::invoke(context, input).await,
        "ListPermissions" | "list_permissions" => op_list_permissions::invoke(context, input).await,
        "ListReplacePermissionAssociationsWork" | "list_replace_permission_associations_work" => op_list_replace_permission_associations_work::invoke(context, input).await,
        "ListSourceAssociations" | "list_source_associations" => op_list_source_associations::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "ram"))),
    }
}
