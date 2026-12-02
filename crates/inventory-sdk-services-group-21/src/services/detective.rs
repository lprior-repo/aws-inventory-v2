use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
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
    matches!(operation, "ListGraphs" | "list_graphs" | "ListInvitations" | "list_invitations" | "ListMembers" | "list_members" | "ListOrganizationAdminAccounts" | "list_organization_admin_accounts")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListGraphs" | "list_graphs" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_graphs::invoke(context, input)); future.await }
        "ListInvitations" | "list_invitations" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_invitations::invoke(context, input)); future.await }
        "ListMembers" | "list_members" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_members::invoke(context, input)); future.await }
        "ListOrganizationAdminAccounts" | "list_organization_admin_accounts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_organization_admin_accounts::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "detective"))),
    }
}
