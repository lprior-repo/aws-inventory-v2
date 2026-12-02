use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "sso_admin/op_list_account_assignments.rs"]
mod op_list_account_assignments;
#[path = "sso_admin/op_list_accounts_for_provisioned_permission_set.rs"]
mod op_list_accounts_for_provisioned_permission_set;
#[path = "sso_admin/op_list_application_access_scopes.rs"]
mod op_list_application_access_scopes;
#[path = "sso_admin/op_list_application_assignments.rs"]
mod op_list_application_assignments;
#[path = "sso_admin/op_list_application_authentication_methods.rs"]
mod op_list_application_authentication_methods;
#[path = "sso_admin/op_list_applications.rs"]
mod op_list_applications;
#[path = "sso_admin/op_list_instances.rs"]
mod op_list_instances;
#[path = "sso_admin/op_list_permission_sets.rs"]
mod op_list_permission_sets;
#[path = "sso_admin/op_list_trusted_token_issuers.rs"]
mod op_list_trusted_token_issuers;

fn client(context: &Context) -> Result<aws_sdk_ssoadmin::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_ssoadmin::Client>("aws_sdk_ssoadmin", context.max_body_bytes(), || {
        let config = aws_sdk_ssoadmin::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_ssoadmin::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "ListAccountAssignments" | "list_account_assignments" | "ListAccountsForProvisionedPermissionSet" | "list_accounts_for_provisioned_permission_set" | "ListApplicationAccessScopes" | "list_application_access_scopes" | "ListApplicationAssignments" | "list_application_assignments" | "ListApplicationAuthenticationMethods" | "list_application_authentication_methods" | "ListApplications" | "list_applications" | "ListInstances" | "list_instances" | "ListPermissionSets" | "list_permission_sets" | "ListTrustedTokenIssuers" | "list_trusted_token_issuers")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "ListAccountAssignments" | "list_account_assignments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_account_assignments::invoke(context, input)); future.await }
        "ListAccountsForProvisionedPermissionSet" | "list_accounts_for_provisioned_permission_set" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_accounts_for_provisioned_permission_set::invoke(context, input)); future.await }
        "ListApplicationAccessScopes" | "list_application_access_scopes" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_application_access_scopes::invoke(context, input)); future.await }
        "ListApplicationAssignments" | "list_application_assignments" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_application_assignments::invoke(context, input)); future.await }
        "ListApplicationAuthenticationMethods" | "list_application_authentication_methods" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_application_authentication_methods::invoke(context, input)); future.await }
        "ListApplications" | "list_applications" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_applications::invoke(context, input)); future.await }
        "ListInstances" | "list_instances" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_instances::invoke(context, input)); future.await }
        "ListPermissionSets" | "list_permission_sets" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_permission_sets::invoke(context, input)); future.await }
        "ListTrustedTokenIssuers" | "list_trusted_token_issuers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_trusted_token_issuers::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "sso-admin"))),
    }
}
