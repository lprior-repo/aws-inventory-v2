use inventory_core::record::Value;
use inventory_sdk_runtime::{Context, Page, SdkServiceError};

mod shared;
use shared::*;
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
    match operation {
        "DescribeAccount" | "describe_account" => true,
        "DescribeCreateAccountStatus" | "describe_create_account_status" => true,
        "DescribeOrganization" | "describe_organization" => true,
        "DescribeResourcePolicy" | "describe_resource_policy" => true,
        "ListAWSServiceAccessForOrganization" | "list_aws_service_access_for_organization" => true,
        "ListAccounts" | "list_accounts" => true,
        "ListCreateAccountStatus" | "list_create_account_status" => true,
        "ListDelegatedAdministrators" | "list_delegated_administrators" => true,
        "ListDelegatedServicesForAccount" | "list_delegated_services_for_account" => true,
        "ListInboundResponsibilityTransfers" | "list_inbound_responsibility_transfers" => true,
        "ListOutboundResponsibilityTransfers" | "list_outbound_responsibility_transfers" => true,
        "ListRoots" | "list_roots" => true,
        _ => false,
    }
}

pub(crate) async fn invoke(context: &Context, operation: &str, input: Value) -> Result<Page, SdkServiceError> {
    match operation {
        "DescribeAccount" | "describe_account" => op_describe_account::invoke(context, input).await,
        "DescribeCreateAccountStatus" | "describe_create_account_status" => op_describe_create_account_status::invoke(context, input).await,
        "DescribeOrganization" | "describe_organization" => op_describe_organization::invoke(context, input).await,
        "DescribeResourcePolicy" | "describe_resource_policy" => op_describe_resource_policy::invoke(context, input).await,
        "ListAWSServiceAccessForOrganization" | "list_aws_service_access_for_organization" => op_list_aws_service_access_for_organization::invoke(context, input).await,
        "ListAccounts" | "list_accounts" => op_list_accounts::invoke(context, input).await,
        "ListCreateAccountStatus" | "list_create_account_status" => op_list_create_account_status::invoke(context, input).await,
        "ListDelegatedAdministrators" | "list_delegated_administrators" => op_list_delegated_administrators::invoke(context, input).await,
        "ListDelegatedServicesForAccount" | "list_delegated_services_for_account" => op_list_delegated_services_for_account::invoke(context, input).await,
        "ListInboundResponsibilityTransfers" | "list_inbound_responsibility_transfers" => op_list_inbound_responsibility_transfers::invoke(context, input).await,
        "ListOutboundResponsibilityTransfers" | "list_outbound_responsibility_transfers" => op_list_outbound_responsibility_transfers::invoke(context, input).await,
        "ListRoots" | "list_roots" => op_list_roots::invoke(context, input).await,
        _ => Err(SdkServiceError::invalid_input(format!("unsupported operation {operation} for {}", "organizations"))),
    }
}
