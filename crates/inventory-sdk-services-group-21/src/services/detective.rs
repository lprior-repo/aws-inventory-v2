use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
#[path = "detective/op_list_graphs.rs"]
mod op_list_graphs;
#[path = "detective/op_list_invitations.rs"]
mod op_list_invitations;
#[path = "detective/op_list_members.rs"]
mod op_list_members;
#[path = "detective/op_list_organization_admin_accounts.rs"]
mod op_list_organization_admin_accounts;

fn client(context: &Context) -> Result<aws_sdk_detective::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_detective::Client>("aws_sdk_detective", context.max_body_bytes(), || {
        let config = aws_sdk_detective::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_detective::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    match operation {
        "ListGraphs" | "list_graphs" => true,
        "ListInvitations" | "list_invitations" => true,
        "ListMembers" | "list_members" => true,
        "ListOrganizationAdminAccounts" | "list_organization_admin_accounts" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListGraphs" | "list_graphs" => op_list_graphs::invoke(context, input).await,
        "ListInvitations" | "list_invitations" => op_list_invitations::invoke(context, input).await,
        "ListMembers" | "list_members" => op_list_members::invoke(context, input).await,
        "ListOrganizationAdminAccounts" | "list_organization_admin_accounts" => op_list_organization_admin_accounts::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "detective"))),
    }
}
