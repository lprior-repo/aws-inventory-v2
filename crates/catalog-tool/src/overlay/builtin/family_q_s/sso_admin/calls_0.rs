use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListInstances",
        "Instances",
        "InstanceArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListPermissionSets",
        "PermissionSets",
        "$",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("InstanceArn", "ListInstances", "InstanceArn")]),
    Inventory::arn(
        "ListApplications",
        "Applications",
        "ApplicationArn",
        Inventory::NEXT_REGION,
    )
    .input(&[
        Input::Account("Filter.ApplicationAccount"),
        Input::Parent("InstanceArn", "ListInstances", "InstanceArn"),
    ]),
    Inventory::arn(
        "ListTrustedTokenIssuers",
        "TrustedTokenIssuers",
        "TrustedTokenIssuerArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("InstanceArn", "ListInstances", "InstanceArn")]),
    Inventory::correlated_request(
        "ListAccountsForProvisionedPermissionSet",
        "AccountIds",
        &["InstanceArn", "PermissionSetArn"],
        &["$"],
        Inventory::NEXT_REGION,
    )
    .input(&[
        Input::Parent("InstanceArn", "ListInstances", "InstanceArn"),
        Input::Parent("PermissionSetArn", "ListPermissionSets", "$"),
    ]),
    Inventory::correlated(
        "ListApplicationAssignments",
        "ApplicationAssignments",
        "ApplicationArn",
        &["PrincipalId", "PrincipalType"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "ApplicationArn",
        "ListApplications",
        "ApplicationArn",
    )]),
    Inventory::correlated(
        "ListApplicationAccessScopes",
        "Scopes",
        "ApplicationArn",
        &["Scope"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "ApplicationArn",
        "ListApplications",
        "ApplicationArn",
    )]),
    Inventory::correlated_request(
        "ListAccountAssignments",
        "AccountAssignments",
        &["InstanceArn", "PermissionSetArn", "AccountId"],
        &["PrincipalId", "PrincipalType"],
        Inventory::NEXT_REGION,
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
    Inventory::correlated(
        "ListApplicationAuthenticationMethods",
        "AuthenticationMethods",
        "ApplicationArn",
        &["AuthenticationMethodType"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "ApplicationArn",
        "ListApplications",
        "ApplicationArn",
    )]),
];
