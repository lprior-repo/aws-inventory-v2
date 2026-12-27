use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListInstances",
        items: "Instances",
        identity: ResourceIdentity::Arn("InstanceArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListPermissionSets",
        items: "PermissionSets",
        identity: ResourceIdentity::Arn("$"),
        input: &[Input::Parent("InstanceArn", "ListInstances", "InstanceArn")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListApplications",
        items: "Applications",
        identity: ResourceIdentity::Arn("ApplicationArn"),
        input: &[
            Input::Account("Filter.ApplicationAccount"),
            Input::Parent("InstanceArn", "ListInstances", "InstanceArn"),
        ],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListTrustedTokenIssuers",
        items: "TrustedTokenIssuers",
        identity: ResourceIdentity::Arn("TrustedTokenIssuerArn"),
        input: &[Input::Parent("InstanceArn", "ListInstances", "InstanceArn")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAccountsForProvisionedPermissionSet",
        items: "AccountIds",
        identity: ResourceIdentity::CorrelatedRequest(&["InstanceArn", "PermissionSetArn"], &["$"]),
        input: &[
            Input::Parent("InstanceArn", "ListInstances", "InstanceArn"),
            Input::Parent("PermissionSetArn", "ListPermissionSets", "$"),
        ],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListApplicationAssignments",
        items: "ApplicationAssignments",
        identity: ResourceIdentity::Correlated("ApplicationArn", &["PrincipalId", "PrincipalType"]),
        input: &[Input::Parent(
            "ApplicationArn",
            "ListApplications",
            "ApplicationArn",
        )],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListApplicationAccessScopes",
        items: "Scopes",
        identity: ResourceIdentity::Correlated("ApplicationArn", &["Scope"]),
        input: &[Input::Parent(
            "ApplicationArn",
            "ListApplications",
            "ApplicationArn",
        )],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAccountAssignments",
        items: "AccountAssignments",
        identity: ResourceIdentity::CorrelatedRequest(
            &["InstanceArn", "PermissionSetArn", "AccountId"],
            &["PrincipalId", "PrincipalType"],
        ),
        input: &[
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
        ],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListApplicationAuthenticationMethods",
        items: "AuthenticationMethods",
        identity: ResourceIdentity::Correlated("ApplicationArn", &["AuthenticationMethodType"]),
        input: &[Input::Parent(
            "ApplicationArn",
            "ListApplications",
            "ApplicationArn",
        )],
        ..Inventory::NEXT_REGION
    },
];
