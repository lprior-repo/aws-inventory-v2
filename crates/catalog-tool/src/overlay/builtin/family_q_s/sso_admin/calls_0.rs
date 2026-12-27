use super::super::construction::{Input, Inventory, arn, correlated, correlated_request};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListInstances", "Instances", "InstanceArn"),
    arn("ListPermissionSets", "PermissionSets", "$").input(&[Input::Parent(
        "InstanceArn",
        "ListInstances",
        "InstanceArn",
    )]),
    arn("ListApplications", "Applications", "ApplicationArn").input(&[
        Input::Account("Filter.ApplicationAccount"),
        Input::Parent("InstanceArn", "ListInstances", "InstanceArn"),
    ]),
    arn(
        "ListTrustedTokenIssuers",
        "TrustedTokenIssuers",
        "TrustedTokenIssuerArn",
    )
    .input(&[Input::Parent("InstanceArn", "ListInstances", "InstanceArn")]),
    correlated_request(
        "ListAccountsForProvisionedPermissionSet",
        "AccountIds",
        &["InstanceArn", "PermissionSetArn"],
        &["$"],
    )
    .input(&[
        Input::Parent("InstanceArn", "ListInstances", "InstanceArn"),
        Input::Parent("PermissionSetArn", "ListPermissionSets", "$"),
    ]),
    correlated(
        "ListApplicationAssignments",
        "ApplicationAssignments",
        "ApplicationArn",
        &["PrincipalId", "PrincipalType"],
    )
    .input(&[Input::Parent(
        "ApplicationArn",
        "ListApplications",
        "ApplicationArn",
    )]),
    correlated(
        "ListApplicationAccessScopes",
        "Scopes",
        "ApplicationArn",
        &["Scope"],
    )
    .input(&[Input::Parent(
        "ApplicationArn",
        "ListApplications",
        "ApplicationArn",
    )]),
    correlated_request(
        "ListAccountAssignments",
        "AccountAssignments",
        &["InstanceArn", "PermissionSetArn", "AccountId"],
        &["PrincipalId", "PrincipalType"],
    )
    .input(&[
        Input::Context(
            "InstanceArn",
            "ListAccountsForProvisionedPermissionSet",
            "InstanceArn",
        ),
        Input::Context(
            "PermissionSetArn",
            "ListAccountsForProvisionedPermissionSet",
            "PermissionSetArn",
        ),
        Input::Parent("AccountId", "ListAccountsForProvisionedPermissionSet", "$"),
    ]),
    correlated(
        "ListApplicationAuthenticationMethods",
        "AuthenticationMethods",
        "ApplicationArn",
        &["AuthenticationMethodType"],
    )
    .input(&[Input::Parent(
        "ApplicationArn",
        "ListApplications",
        "ApplicationArn",
    )]),
];
