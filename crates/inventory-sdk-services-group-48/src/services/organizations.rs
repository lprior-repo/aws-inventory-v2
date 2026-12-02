use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
#[path = "organizations/op_describe_account.rs"]
mod op_describe_account;
#[path = "organizations/op_describe_create_account_status.rs"]
mod op_describe_create_account_status;
#[path = "organizations/op_describe_organization.rs"]
mod op_describe_organization;
#[path = "organizations/op_describe_resource_policy.rs"]
mod op_describe_resource_policy;
#[path = "organizations/op_list_aws_service_access_for_organization.rs"]
mod op_list_aws_service_access_for_organization;
#[path = "organizations/op_list_accounts.rs"]
mod op_list_accounts;
#[path = "organizations/op_list_create_account_status.rs"]
mod op_list_create_account_status;
#[path = "organizations/op_list_delegated_administrators.rs"]
mod op_list_delegated_administrators;
#[path = "organizations/op_list_delegated_services_for_account.rs"]
mod op_list_delegated_services_for_account;
#[path = "organizations/op_list_inbound_responsibility_transfers.rs"]
mod op_list_inbound_responsibility_transfers;
#[path = "organizations/op_list_outbound_responsibility_transfers.rs"]
mod op_list_outbound_responsibility_transfers;
#[path = "organizations/op_list_roots.rs"]
mod op_list_roots;

fn client(context: &Context) -> Result<aws_sdk_organizations::Client, SdkServiceError> {
    context.sdk_client::<aws_sdk_organizations::Client>("aws_sdk_organizations", context.max_body_bytes(), || {
        let config = aws_sdk_organizations::config::Builder::from(context.sdk_config())
            .region(context.region().clone());
        let config = match context.endpoint_url() {
            Some(endpoint) => config.endpoint_url(endpoint.to_owned()),
        None => config,
        };
        aws_sdk_organizations::Client::from_conf(config.build())
    })
}

pub(crate) fn supports(operation: &str) -> bool {
    matches!(operation, "DescribeAccount" | "describe_account" | "DescribeCreateAccountStatus" | "describe_create_account_status" | "DescribeOrganization" | "describe_organization" | "DescribeResourcePolicy" | "describe_resource_policy" | "ListAWSServiceAccessForOrganization" | "list_aws_service_access_for_organization" | "ListAccounts" | "list_accounts" | "ListCreateAccountStatus" | "list_create_account_status" | "ListDelegatedAdministrators" | "list_delegated_administrators" | "ListDelegatedServicesForAccount" | "list_delegated_services_for_account" | "ListInboundResponsibilityTransfers" | "list_inbound_responsibility_transfers" | "ListOutboundResponsibilityTransfers" | "list_outbound_responsibility_transfers" | "ListRoots" | "list_roots")
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccount" | "describe_account" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_account::invoke(context, input)); future.await }
        "DescribeCreateAccountStatus" | "describe_create_account_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_create_account_status::invoke(context, input)); future.await }
        "DescribeOrganization" | "describe_organization" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_organization::invoke(context, input)); future.await }
        "DescribeResourcePolicy" | "describe_resource_policy" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_describe_resource_policy::invoke(context, input)); future.await }
        "ListAWSServiceAccessForOrganization" | "list_aws_service_access_for_organization" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_aws_service_access_for_organization::invoke(context, input)); future.await }
        "ListAccounts" | "list_accounts" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_accounts::invoke(context, input)); future.await }
        "ListCreateAccountStatus" | "list_create_account_status" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_create_account_status::invoke(context, input)); future.await }
        "ListDelegatedAdministrators" | "list_delegated_administrators" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_delegated_administrators::invoke(context, input)); future.await }
        "ListDelegatedServicesForAccount" | "list_delegated_services_for_account" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_delegated_services_for_account::invoke(context, input)); future.await }
        "ListInboundResponsibilityTransfers" | "list_inbound_responsibility_transfers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_inbound_responsibility_transfers::invoke(context, input)); future.await }
        "ListOutboundResponsibilityTransfers" | "list_outbound_responsibility_transfers" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_outbound_responsibility_transfers::invoke(context, input)); future.await }
        "ListRoots" | "list_roots" => { let future: inventory_sdk_runtime::InvokeFuture<'_> = Box::pin(op_list_roots::invoke(context, input)); future.await }
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "organizations"))),
    }
}
