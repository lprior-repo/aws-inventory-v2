use super::support::*;
use crate::overlay::{
    ContextSource, IdentityField, MissingSelected, RowOperand, RowPolicy, RowPredicate,
    RowValueType,
};

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddCustomAttributes",
            deferred_missing_binding(
                &["UserPoolId", "CustomAttributes"],
                "Adds additional user attributes to the user pool schema. Custom attributes can be mutable or immutable and have a custom: or dev: prefix. For more information, see Custom attributes . Amazon Cognito evaluates Identity and Access…",
            ),
        ),
        (
            "AdminGetDevice",
            deferred_missing_binding(
                &["DeviceKey", "UserPoolId", "Username"],
                "Given the device key, returns details for a user's device. For more information, see Working with devices . Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API operation. For this…",
            ),
        ),
        (
            "AdminLinkProviderForUser",
            deferred_missing_binding(
                &["UserPoolId", "DestinationUser", "SourceUser"],
                "Links an existing user account in a user pool, or DestinationUser , to an identity from an external IdP, or SourceUser , based on a specified attribute name and value from the external IdP. This operation connects a local user…",
            ),
        ),
        (
            "AdminListUserAuthEvents",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Requests a history of user activity and any risks detected as part of Amazon Cognito threat protection. For more information, see Viewing user event history . Amazon Cognito evaluates Identity and Access Management (IAM) policies…",
            ),
        ),
        (
            "AssociateSoftwareToken",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is SecretCode, Session; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Begins setup of time-based one-time password (TOTP) multi-factor authentication (MFA) for a user, with a unique private key that Amazon Cognito generates and returns in the API response. You can authorize an…",
            ),
        ),
        (
            "ChangePassword",
            deferred_missing_binding(
                &["ProposedPassword", "AccessToken"],
                "Changes the password for the currently signed-in user. Authorize this action with a signed-in user's access token. It must include the scope aws.cognito.signin.user.admin . Amazon Cognito doesn't evaluate Identity and Access…",
            ),
        ),
        (
            "CompleteWebAuthnRegistration",
            deferred_missing_binding(
                &["AccessToken", "Credential"],
                "Completes registration of a passkey authenticator for the currently signed-in user. Authorize this action with a signed-in user's access token. It must include the scope aws.cognito.signin.user.admin .",
            ),
        ),
        (
            "CreateGroup",
            deferred_missing_binding(
                &["GroupName", "UserPoolId"],
                "Creates a new group in the specified user pool. For more information about user pool groups, see Adding groups to a user pool . Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API…",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DeleteIdentityProvider",
            deferred_missing_binding(
                &["UserPoolId", "ProviderName"],
                "Deletes a user pool identity provider (IdP). After you delete an IdP, users can no longer sign in to your user pool through that IdP. For more information about user pool IdPs, see Third-party IdP sign-in . Amazon Cognito…",
            ),
        ),
        (
            "DeleteWebAuthnCredential",
            deferred_missing_binding(
                &["AccessToken", "CredentialId"],
                "Deletes a registered passkey, or WebAuthn, authenticator for the currently signed-in user. Authorize this action with a signed-in user's access token. It must include the scope aws.cognito.signin.user.admin . Amazon Cognito…",
            ),
        ),
        (
            "DescribeResourceServer",
            deferred_missing_binding(
                &["UserPoolId", "Identifier"],
                "Describes a resource server. For more information about resource servers, see Access control with resource servers .",
            ),
        ),
        (
            "DescribeTerms",
            deferred_missing_binding(
                &["TermsId", "UserPoolId"],
                "Returns details for the requested terms documents ID. For more information, see Terms documents . Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API operation. For this operation, you…",
            ),
        ),
        (
            "DescribeTermsByClient",
            deferred_missing_binding(
                &["ClientId", "UserPoolId", "TermsName"],
                "Returns details for the terms documents that are associated with an app client, identified by the app client ID, user pool ID, and terms name. For more information, see Terms documents . To call DescribeTermsByClient , you must…",
            ),
        ),
        ("DescribeUserImportJob", denied(DenyReason::Secret)),
        (
            "DescribeUserPool",
            deferred(
                "Returns message and email templates and Lambda configuration, not just the safe ListUserPools summary; this broad response is not authorized by selecting only metadata.",
            ),
        ),
        ("DescribeUserPoolClient", denied(DenyReason::Secret)),
        (
            "ForgetDevice",
            deferred_missing_binding(
                &["DeviceKey"],
                "Given a device key, deletes a remembered device as the currently signed-in user. For more information about device authentication, see Working with user devices in your user pool . Authorize this action with a signed-in user's…",
            ),
        ),
        (
            "GetDevice",
            deferred_missing_binding(
                &["DeviceKey"],
                "Given a device key, returns information about a remembered device for the current user. For more information about device authentication, see Working with user devices in your user pool . Authorize this action with a signed-in…",
            ),
        ),
        (
            "GetGroup",
            deferred_missing_binding(
                &["GroupName", "UserPoolId"],
                "Given a user pool ID and a group name, returns information about the user group. For more information about user pool groups, see Adding groups to a user pool . Amazon Cognito evaluates Identity and Access Management (IAM)…",
            ),
        ),
        (
            "GetIdentityProviderByIdentifier",
            deferred_missing_binding(
                &["UserPoolId", "IdpIdentifier"],
                "Given the identifier of an identity provider (IdP), for example examplecorp , returns information about the user pool configuration for that IdP. For more information about IdPs, see Third-party IdP sign-in .",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetUser",
            deferred_missing_binding(
                &["AccessToken"],
                "Gets user attributes and and MFA settings for the currently signed-in user. Authorize this action with a signed-in user's access token. It must include the scope aws.cognito.signin.user.admin . Amazon Cognito doesn't evaluate…",
            ),
        ),
        (
            "ListDevices",
            deferred_missing_binding(
                &["AccessToken"],
                "Lists the devices that Amazon Cognito has registered to the currently signed-in user. For more information about device authentication, see Working with user devices in your user pool . Authorize this action with a signed-in…",
            ),
        ),
        (
            "ListGroups",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("UserPoolId")?,
                    Binding::From {
                        operation: name("ListUserPools")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("UserPoolId")?, path("GroupName")?],
                ..read(
                    "Groups",
                    Identity::Key(vec![path("UserPoolId")?, path("GroupName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListIdentityProviders",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("UserPoolId")?,
                    Binding::From {
                        operation: name("ListUserPools")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ProviderName")?],
                ..read(
                    "Providers",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("UserPoolId")?),
                        IdentityField::Selected(path("ProviderName")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListResourceServers",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("UserPoolId")?,
                    Binding::From {
                        operation: name("ListUserPools")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                row_policy: RowPolicy {
                    owned: Some(RowPredicate::Absent(RowOperand {
                        source: ContextSource::SelectedItem,
                        path: path("ManagedBy")?,
                        value_type: RowValueType::String,
                    })),
                    assertions: vec![RowPredicate::SelectedRequestEquals {
                        selected: path("UserPoolId")?,
                        request: path("UserPoolId")?,
                        value_type: RowValueType::String,
                        missing: MissingSelected::Reject,
                    }],
                    ..RowPolicy::default()
                },
                queryable: vec![path("UserPoolId")?, path("Identifier")?],
                ..read(
                    "ResourceServers",
                    Identity::Key(vec![path("UserPoolId")?, path("Identifier")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceArn"],
                "Lists the tags that are assigned to an Amazon Cognito user pool. For more information, see Tagging resources .",
            ),
        ),
        (
            "ListTerms",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("UserPoolId")?,
                    Binding::From {
                        operation: name("ListUserPools")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("TermsId")?],
                ..read(
                    "Terms",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("UserPoolId")?),
                        IdentityField::Selected(path("TermsId")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        ("ListUserImportJobs", denied(DenyReason::Secret)),
        (
            "ListUserPoolClients",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("UserPoolId")?,
                    Binding::From {
                        operation: name("ListUserPools")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("UserPoolId")?, path("ClientId")?],
                ..read(
                    "UserPoolClients",
                    Identity::Key(vec![path("UserPoolId")?, path("ClientId")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListUserPools",
            OperationOverlay {
                fixed: [(path("MaxResults")?, FixedValue::Integer(60))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("Id")?],
                ..read(
                    "UserPools",
                    Identity::Key(vec![path("Id")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListUsersInGroup",
            deferred_missing_binding(
                &["UserPoolId", "GroupName"],
                "Given a user pool ID and a group name, returns a list of users in the group. For more information about user pool groups, see Adding groups to a user pool . Amazon Cognito evaluates Identity and Access Management (IAM) policies…",
            ),
        ),
        (
            "ListWebAuthnCredentials",
            deferred_missing_binding(
                &["AccessToken"],
                "Generates a list of the currently signed-in user's registered passkey, or WebAuthn, credentials. Authorize this action with a signed-in user's access token. It must include the scope aws.cognito.signin.user.admin . Amazon Cognito…",
            ),
        ),
        (
            "SetLogDeliveryConfiguration",
            deferred_missing_binding(
                &["UserPoolId", "LogConfigurations"],
                "Sets up or modifies the logging configuration of a user pool. User pools can export user notification logs and, when threat protection is active, user-activity logs. For more information, see Exporting user pool logs .",
            ),
        ),
        (
            "DescribeCIMDPolicy",
            deferred_missing_binding(
                &["UserPoolId", "CIMDPolicyId"],
                "Returns the configuration of a Client ID Metadata Document (CIMD) policy.",
            ),
        ),
        (
            "DescribePointInTimeRecovery",
            deferred_missing_binding(
                &["UserPoolId", "RestoreId"],
                "Returns details about a point-in-time recovery of a user pool, including its status and the point in time that it restores the user pool to.",
            ),
        ),
        ("GetDerivedToken", denied(DenyReason::Secret)),
        (
            "ListCIMDPolicies",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("UserPoolId")?,
                    Binding::From {
                        operation: name("ListUserPools")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("CIMDPolicyId")?, path("PolicyName")?],
                ..read(
                    "CIMDPolicies",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("UserPoolId")?),
                        IdentityField::Selected(path("CIMDPolicyId")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListClientMetadataURLs",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [
                    (
                        path("UserPoolId")?,
                        Binding::From {
                            operation: name("ListUserPools")?,
                            path: path("Id")?,
                        },
                    ),
                    (
                        path("CIMDPolicyId")?,
                        Binding::From {
                            operation: name("ListCIMDPolicies")?,
                            path: path("CIMDPolicyId")?,
                        },
                    ),
                ]
                .into_iter()
                .collect(),
                queryable: vec![path("URL")?],
                ..read(
                    "ClientMetadataURLs",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("UserPoolId")?),
                        IdentityField::Request(path("CIMDPolicyId")?),
                        IdentityField::Selected(path("URL")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListPointInTimeRecoveries",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("UserPoolId")?,
                    Binding::From {
                        operation: name("ListUserPools")?,
                        path: path("Id")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("RestoreId")?],
                ..read(
                    "Restorations",
                    Identity::CorrelatedKey(vec![
                        IdentityField::Request(path("UserPoolId")?),
                        IdentityField::Selected(path("RestoreId")?),
                    ]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "SetUICustomization",
            deferred_missing_binding(
                &["UserPoolId"],
                "Configures UI branding settings for domains with the hosted UI (classic) branding version. Your user pool must have a domain. Configure a domain with . Set the default configuration for all clients with a ClientId of ALL . When…",
            ),
        ),
        (
            "SetUserPoolMfaConfig",
            deferred_missing_binding(
                &["UserPoolId"],
                "Sets user pool multi-factor authentication (MFA) and passkey configuration. For more information about user pool MFA, see Adding MFA . For more information about WebAuthn passkeys see Authentication flows . This action might…",
            ),
        ),
        (
            "StartUserImportJob",
            deferred_missing_binding(
                &["UserPoolId", "JobId"],
                "Instructs your user pool to start importing users from a CSV file that contains their usernames and attributes. For more information about importing users from a CSV file, see Importing users from a CSV file .",
            ),
        ),
        (
            "StopUserImportJob",
            deferred_missing_binding(
                &["UserPoolId", "JobId"],
                "Instructs your user pool to stop a running job that's importing users from a CSV file that contains their usernames and attributes. For more information about importing users from a CSV file, see Importing users from a CSV file .",
            ),
        ),
        (
            "UpdateGroup",
            deferred_missing_binding(
                &["GroupName", "UserPoolId"],
                "Given the name of a user pool group, updates any of the properties for precedence, IAM role, or description. For more information about user pool groups, see Adding groups to a user pool . Amazon Cognito evaluates Identity and…",
            ),
        ),
        (
            "UpdateManagedLoginBranding",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ManagedLoginBranding; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Configures the branding settings for a user pool style. This operation is the programmatic option for the configuration of a style in the branding editor. Provides values for UI customization in a Settings JSON object and image…",
            ),
        ),
        (
            "UpdateResourceServer",
            deferred_missing_binding(
                &["UserPoolId", "Identifier", "Name"],
                "Updates the name and scopes of a resource server. All other fields are read-only. For more information about resource servers, see Access control with resource servers . If you don't provide a value for an attribute, it is set to…",
            ),
        ),
    ])
}

// Explicit review decisions; Smithy supplies diagnostic text only.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AddUserPoolClientSecret",
    "AdminAddUserToGroup",
    "AdminConfirmSignUp",
    "AdminCreateUser",
    "AdminDeleteSoftwareToken",
    "AdminDeleteUser",
    "AdminDeleteUserAttributes",
    "AdminDisableProviderForUser",
    "AdminDisableUser",
    "AdminEnableUser",
    "AdminForgetDevice",
    "AdminGetUser",
    "AdminGetUserAuthFactors",
    "AdminInitiateAuth",
    "AdminListDevices",
    "AdminListGroupsForUser",
    "AdminListUserSessions",
    "AdminRemoveUserFromGroup",
    "AdminResetUserPassword",
    "AdminRespondToAuthChallenge",
    "AdminRevokeUserSession",
    "AdminSetUserMFAPreference",
    "AdminSetUserPassword",
    "AdminSetUserSettings",
    "AdminUpdateAuthEventFeedback",
    "AdminUpdateDeviceStatus",
    "AdminUpdateUserAttributes",
    "AdminUserGlobalSignOut",
    "ConfirmDevice",
    "ConfirmForgotPassword",
    "ConfirmSignUp",
    "CreateIdentityProvider",
    "CreateManagedLoginBranding",
    "CreateResourceServer",
    "CreateTerms",
    "CreateUserImportJob",
    "CreateUserPool",
    "CreateUserPoolClient",
    "CreateUserPoolDomain",
    "CreateUserPoolReplica",
    "DeleteGroup",
    "DeleteManagedLoginBranding",
    "DeleteResourceServer",
    "DeleteTerms",
    "DeleteUser",
    "DeleteUserAttributes",
    "DeleteUserPool",
    "DeleteUserPoolClient",
    "DeleteUserPoolClientSecret",
    "DeleteUserPoolDomain",
    "DeleteUserPoolReplica",
    "DescribeIdentityProvider",
    "DescribeManagedLoginBranding",
    "DescribeManagedLoginBrandingByClient",
    "DescribeRiskConfiguration",
    "DescribeUserPoolDomain",
    "ForgotPassword",
    "GetCSVHeader",
    "GetClientToken",
    "GetLogDeliveryConfiguration",
    "GetProvisionedLimit",
    "GetSigningCertificate",
    "GetTokensFromRefreshToken",
    "GetUICustomization",
    "GetUserAttributeVerificationCode",
    "GetUserAuthFactors",
    "GetUserPoolClientSessionConfiguration",
    "GetUserPoolMfaConfig",
    "GetUserPoolSessionConfiguration",
    "GlobalSignOut",
    "InitiateAuth",
    "ListUserPoolClientSecrets",
    "ListUserPoolReplicas",
    "ListUserSessions",
    "ListUsers",
    "ResendConfirmationCode",
    "RespondToAuthChallenge",
    "RevokeToken",
    "RevokeUserSession",
    "SetRiskConfiguration",
    "SetUserMFAPreference",
    "SetUserPoolClientSessionConfiguration",
    "SetUserPoolSessionConfiguration",
    "SetUserSettings",
    "SignUp",
    "StartWebAuthnRegistration",
    "TagResource",
    "UntagResource",
    "UpdateAuthEventFeedback",
    "UpdateDeviceStatus",
    "UpdateIdentityProvider",
    "UpdateProvisionedLimit",
    "UpdateTerms",
    "UpdateUserAttributes",
    "UpdateUserPool",
    "UpdateUserPoolClient",
    "UpdateUserPoolDomain",
    "UpdateUserPoolReplica",
    "VerifySoftwareToken",
    "VerifyUserAttribute",
];
