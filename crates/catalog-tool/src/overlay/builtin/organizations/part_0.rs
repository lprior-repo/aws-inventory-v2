use super::super::lowering::{arn, cursor, from_binding, keys, operations, plan};
use super::super::path;
use crate::overlay::{FixedValue, Identity, IdentityField, NameError, OperationOverlay, Paginator};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(operations! {
        "DescribeAccount" => plan!(Expand Account "Account", arn("Arn")?, Paginator::None,
            bind: from_binding("AccountId", "ListAccounts", "Id")?,
            exclude_response_members: vec![path("Account.Email")?]),
        "DescribeCreateAccountStatus" => plan!(Expand Account "CreateAccountStatus", keys(&["Id"])?, Paginator::None,
            bind: from_binding("CreateAccountRequestId", "ListCreateAccountStatus", "Id")?),
        "DescribeOrganization" => plan!(Enumerate Account "Organization", arn("Arn")?, Paginator::None,
            exclude_response_members: vec![path("Organization.MasterAccountEmail")?]),
        "DescribeResourcePolicy" => plan!(
            Enumerate Account "ResourcePolicy", arn("ResourcePolicySummary.Arn")?, Paginator::None),
        "ListAWSServiceAccessForOrganization" => plan!(
            Enumerate Account "EnabledServicePrincipals", keys(&["ServicePrincipal"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(20)),
        "ListAccounts" => plan!(Enumerate Account "Accounts", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(20),
            exclude_response_members: vec![path("Accounts.Email")?]),
        "ListCreateAccountStatus" => plan!(
            Enumerate Account "CreateAccountStatuses", keys(&["Id"])?, cursor("NextToken", "NextToken")?,
            page_size: Some(20)),
        "ListDelegatedAdministrators" => plan!(
            Enumerate Account "DelegatedAdministrators", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(20),
            exclude_response_members: vec![path("DelegatedAdministrators.Email")?]),
        "ListInboundResponsibilityTransfers" => plan!(
            Enumerate Account "ResponsibilityTransfers", arn("Arn")?, cursor("NextToken", "NextToken")?,
            fixed: [(path("Type")?, FixedValue::String("BILLING".to_owned())), (path("MaxResults")?, FixedValue::Integer(20))].into_iter().collect(),
            exclude_response_members: vec![path("ResponsibilityTransfers.Source.ManagementAccountEmail")?, path("ResponsibilityTransfers.Target.ManagementAccountEmail")?]),
        "ListOutboundResponsibilityTransfers" => plan!(
            Enumerate Account "ResponsibilityTransfers", arn("Arn")?, cursor("NextToken", "NextToken")?,
            fixed: [(path("Type")?, FixedValue::String("BILLING".to_owned())), (path("MaxResults")?, FixedValue::Integer(20))].into_iter().collect(),
            exclude_response_members: vec![path("ResponsibilityTransfers.Source.ManagementAccountEmail")?, path("ResponsibilityTransfers.Target.ManagementAccountEmail")?]),
        "ListRoots" => plan!(Enumerate Account "Roots", arn("Arn")?, cursor("NextToken", "NextToken")?,
            page_size: Some(20)),
        "ListDelegatedServicesForAccount" => plan!(Expand Account "DelegatedServices", Identity::CorrelatedKey(vec![
            IdentityField::Request(path("AccountId")?),
            IdentityField::Selected(path("ServicePrincipal")?),
        ]), cursor("NextToken", "NextToken")?,
            bind: from_binding("AccountId", "ListDelegatedAdministrators", "Id")?),
    })
}
