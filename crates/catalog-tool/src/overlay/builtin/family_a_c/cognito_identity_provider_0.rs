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
            "AddUserPoolClientSecret",
            deferred_missing_binding(
                &["UserPoolId", "ClientId"],
                "Creates a new client secret for an existing confidential user pool app client. Supports up to 2 active secrets per app client for zero-downtime credential rotation workflows.",
            ),
        ),
        (
            "AdminAddUserToGroup",
            deferred_missing_binding(
                &["UserPoolId", "Username", "GroupName"],
                "Adds a user to a group. A user who is in a group can present a preferred-role claim to an identity pool, and populates a cognito:groups claim to their access and identity tokens. Amazon Cognito evaluates Identity and Access…",
            ),
        ),
        (
            "AdminConfirmSignUp",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Confirms user sign-up as an administrator. This request sets a user account active in a user pool that requires confirmation of new user accounts before they can sign in. You can configure your user pool to not send confirmation…",
            ),
        ),
        (
            "AdminCreateUser",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Creates a new user in the specified user pool. If MessageAction isn't set, the default is to send a welcome message via email or phone (SMS). This message is based on a template that you configured in your call to create or…",
            ),
        ),
        (
            "AdminDeleteSoftwareToken",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Deletes a user's registered time-based one-time password (TOTP) multi-factor authentication (MFA) factor, also known as a software token. After this operation, the user can no longer sign in with TOTP MFA, and can register a new…",
            ),
        ),
        (
            "AdminDeleteUser",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Deletes a user profile in your user pool. Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API operation. For this operation, you must use IAM credentials to authorize requests, and you…",
            ),
        ),
        (
            "AdminDeleteUserAttributes",
            deferred_missing_binding(
                &["UserPoolId", "Username", "UserAttributeNames"],
                "Deletes attribute values from a user. This operation doesn't affect tokens for existing user sessions. The next ID token that the user receives will no longer have the deleted attributes. Amazon Cognito evaluates Identity and…",
            ),
        ),
        (
            "AdminDisableProviderForUser",
            deferred_missing_binding(
                &["UserPoolId", "User"],
                "Prevents the user from signing in with the specified external (SAML or social) identity provider (IdP). If the user that you want to deactivate is a Amazon Cognito user pools native username + password user, they can't use their…",
            ),
        ),
        (
            "AdminDisableUser",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Deactivates a user profile and revokes all access tokens for the user. A deactivated user can't sign in, but still appears in the responses to ListUsers API requests. Amazon Cognito evaluates Identity and Access Management (IAM)…",
            ),
        ),
        (
            "AdminEnableUser",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Activates sign-in for a user profile that previously had sign-in access disabled. Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API operation. For this operation, you must use IAM…",
            ),
        ),
        (
            "AdminForgetDevice",
            deferred_missing_binding(
                &["UserPoolId", "Username", "DeviceKey"],
                "Forgets, or deletes, a remembered device from a user's profile. After you forget the device, the user can no longer complete device authentication with that device and when applicable, must submit MFA codes again. For more…",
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
            "AdminGetUser",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Given a username, returns details about a user profile in a user pool. You can specify alias attributes in the Username request parameter. This operation contributes to your monthly active user (MAU) count for the purpose of…",
            ),
        ),
        (
            "AdminGetUserAuthFactors",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Lists the authentication options for a user in a user pool. Returns the following: The user's multi-factor authentication (MFA) preferences. The user's options for choice-based authentication with the USER_AUTH flow. Amazon…",
            ),
        ),
        (
            "AdminInitiateAuth",
            deferred_missing_binding(
                &["UserPoolId", "ClientId", "AuthFlow"],
                "Starts sign-in for applications with a server-side component, for example a traditional web application. This operation specifies the authentication flow that you'd like to begin. The authentication flow that you specify must be…",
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
            "AdminListDevices",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Lists a user's registered devices. Remembered devices are used in authentication services where you offer a \"Remember me\" option for users who you want to permit to sign in without MFA from a trusted device. Users can bypass MFA…",
            ),
        ),
        (
            "AdminListGroupsForUser",
            deferred_missing_binding(
                &["Username", "UserPoolId"],
                "Lists the groups that a user belongs to. User pool groups are identifiers that you can reference from the contents of ID and access tokens, and set preferred IAM roles for identity-pool authentication. For more information, see…",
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
            "AdminListUserSessions",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Lists the active sessions for a specified user as an administrator. The response includes both token sessions and SSO sessions. Only active sessions are returned; revoked and expired sessions aren't included. Amazon Cognito…",
            ),
        ),
        (
            "AdminRemoveUserFromGroup",
            deferred_missing_binding(
                &["UserPoolId", "Username", "GroupName"],
                "Given a username and a group name, removes them from the group. User pool groups are identifiers that you can reference from the contents of ID and access tokens, and set preferred IAM roles for identity-pool authentication. For…",
            ),
        ),
        (
            "AdminResetUserPassword",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Begins the password reset process. Sets the requested user’s account into a RESET_REQUIRED status, and sends them a password-reset code. Your user pool also sends the user a notification with a reset code and the information that…",
            ),
        ),
        (
            "AdminRespondToAuthChallenge",
            deferred_missing_binding(
                &["UserPoolId", "ClientId", "ChallengeName"],
                "Some API operations in a user pool generate a challenge, like a prompt for an MFA code, for device authentication that bypasses MFA, or for a custom authentication challenge. An AdminRespondToAuthChallenge API request provides…",
            ),
        ),
        (
            "AdminRevokeUserSession",
            deferred_missing_binding(
                &["UserPoolId", "Username", "SessionId"],
                "Revokes a specific user session as an administrator. Amazon Cognito revokes all refresh and access tokens that are associated with the session and deletes the session record. You can revoke either a token session or an SSO…",
            ),
        ),
        (
            "AdminSetUserMFAPreference",
            deferred_missing_binding(
                &["Username", "UserPoolId"],
                "Sets the user's multi-factor authentication (MFA) preference, including which MFA options are activated, and if any are preferred. Only one factor can be set as preferred. The preferred MFA factor will be used to authenticate a…",
            ),
        ),
        (
            "AdminSetUserPassword",
            deferred_missing_binding(
                &["UserPoolId", "Username", "Password"],
                "Sets the specified user's password in a user pool. This operation administratively sets a temporary or permanent password for a user. With this operation, you can bypass self-service password changes and permit immediate sign-in…",
            ),
        ),
        (
            "AdminSetUserSettings",
            deferred_missing_binding(
                &["UserPoolId", "Username", "MFAOptions"],
                "This action is no longer supported. You can use it to configure only SMS MFA. You can't use it to configure time-based one-time password (TOTP) software token MFA. Amazon Cognito evaluates Identity and Access Management (IAM)…",
            ),
        ),
        (
            "AdminUpdateAuthEventFeedback",
            deferred_missing_binding(
                &["UserPoolId", "Username", "EventId", "FeedbackValue"],
                "Provides the feedback for an authentication event generated by threat protection features. Your response indicates that you think that the event either was from a valid user or was an unwanted authentication attempt. This…",
            ),
        ),
        (
            "AdminUpdateDeviceStatus",
            deferred_missing_binding(
                &["UserPoolId", "Username", "DeviceKey"],
                "Updates the status of a user's device so that it is marked as remembered or not remembered for the purpose of device authentication. Device authentication is a \"remember me\" mechanism that silently completes sign-in from trusted…",
            ),
        ),
        (
            "AdminUpdateUserAttributes",
            deferred_missing_binding(
                &["UserPoolId", "Username", "UserAttributes"],
                "Updates the specified user's attributes. To delete an attribute from your user, submit the attribute in your API request with a blank value. For custom attributes, you must add a custom: prefix to the attribute name, for example…",
            ),
        ),
        (
            "AdminUserGlobalSignOut",
            deferred_missing_binding(
                &["UserPoolId", "Username"],
                "Invalidates the identity, access, and refresh tokens that Amazon Cognito issued to a user. Call this operation with your administrative credentials when your user signs out of your app. This results in the following behavior.…",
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
            "ConfirmDevice",
            deferred_missing_binding(
                &["AccessToken", "DeviceKey"],
                "Confirms a device that a user wants to remember. A remembered device is a \"Remember me on this device\" option for user pools that perform authentication with the device key of a trusted device in the back end, instead of a…",
            ),
        ),
        (
            "ConfirmForgotPassword",
            deferred_missing_binding(
                &["ClientId", "Username", "ConfirmationCode", "Password"],
                "This public API operation accepts a confirmation code that Amazon Cognito sent to a user and accepts a new password for that user. Amazon Cognito doesn't evaluate Identity and Access Management (IAM) policies in requests for this…",
            ),
        ),
        (
            "ConfirmSignUp",
            deferred_missing_binding(
                &["ClientId", "Username", "ConfirmationCode"],
                "Confirms the account of a new user. This public API operation submits a code that Amazon Cognito sent to your user when they signed up in your user pool. After your user enters their code, they confirm ownership of the email…",
            ),
        ),
        (
            "CreateGroup",
            deferred_missing_binding(
                &["GroupName", "UserPoolId"],
                "Creates a new group in the specified user pool. For more information about user pool groups, see Adding groups to a user pool . Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API…",
            ),
        ),
        (
            "CreateIdentityProvider",
            deferred_missing_binding(
                &[
                    "UserPoolId",
                    "ProviderName",
                    "ProviderType",
                    "ProviderDetails",
                ],
                "Adds a configuration and trust relationship between a third-party identity provider (IdP) and a user pool. Amazon Cognito accepts sign-in with third-party identity providers through managed login and OIDC relying-party libraries.…",
            ),
        ),
        (
            "CreateManagedLoginBranding",
            deferred_missing_binding(
                &["UserPoolId", "ClientId"],
                "Creates a new set of branding settings for a user pool style and associates it with an app client. This operation is the programmatic option for the creation of a new style in the branding editor. Provides values for UI…",
            ),
        ),
        (
            "CreateResourceServer",
            deferred_missing_binding(
                &["UserPoolId", "Identifier", "Name"],
                "Creates a new OAuth2.0 resource server and defines custom scopes within it. Resource servers are associated with custom scopes and machine-to-machine (M2M) authorization. For more information, see Access control with resource…",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateTerms",
            deferred_missing_binding(
                &[
                    "UserPoolId",
                    "ClientId",
                    "TermsName",
                    "TermsSource",
                    "Enforcement",
                ],
                "Creates terms documents for the requested app client. When Terms and conditions and Privacy policy documents are configured, the app client displays links to them in the sign-up page of managed login for the app client. You can…",
            ),
        ),
        (
            "CreateUserImportJob",
            deferred_missing_binding(
                &["JobName", "UserPoolId", "CloudWatchLogsRoleArn"],
                "Creates a user import job. You can import users into user pools from a comma-separated values (CSV) file without adding Amazon Cognito MAU costs to your Amazon Web Services bill. Amazon Cognito evaluates Identity and Access…",
            ),
        ),
        (
            "CreateUserPool",
            deferred_missing_binding(
                &["PoolName"],
                "Creates a new Amazon Cognito user pool. This operation sets basic and advanced configuration options. If you don't provide a value for an attribute, Amazon Cognito sets it to its default value. This action might generate an SMS…",
            ),
        ),
        (
            "CreateUserPoolClient",
            deferred_missing_binding(
                &["UserPoolId", "ClientName"],
                "Creates an app client in a user pool. This operation sets basic and advanced configuration options. Unlike app clients created in the console, Amazon Cognito doesn't automatically assign a branding style to app clients that you…",
            ),
        ),
        (
            "CreateUserPoolDomain",
            deferred_missing_binding(
                &["Domain", "UserPoolId"],
                "A user pool domain hosts managed login, an authorization server and web server for authentication in your application. This operation creates a new user pool prefix domain or custom domain and sets the managed login branding…",
            ),
        ),
        (
            "CreateUserPoolReplica",
            deferred_missing_binding(
                &["UserPoolId", "RegionName"],
                "Creates a replica of an existing user pool in a specified Amazon Web Services Region. The replica enables multi-region replication for high availability and disaster recovery. To create a replica, you must have permissions to…",
            ),
        ),
        (
            "DeleteGroup",
            deferred_missing_binding(
                &["GroupName", "UserPoolId"],
                "Deletes a group from the specified user pool. When you delete a group, that group no longer contributes to users' cognito:preferred_group or cognito:groups claims, and no longer influence access-control decision that are based on…",
            ),
        ),
        (
            "DeleteIdentityProvider",
            deferred_missing_binding(
                &["UserPoolId", "ProviderName"],
                "Deletes a user pool identity provider (IdP). After you delete an IdP, users can no longer sign in to your user pool through that IdP. For more information about user pool IdPs, see Third-party IdP sign-in . Amazon Cognito…",
            ),
        ),
        (
            "DeleteManagedLoginBranding",
            deferred_missing_binding(
                &["ManagedLoginBrandingId", "UserPoolId"],
                "Deletes a managed login branding style. When you delete a style, you delete the branding association for an app client. When an app client doesn't have a style assigned, your managed login pages for that app client are…",
            ),
        ),
        (
            "DeleteResourceServer",
            deferred_missing_binding(
                &["UserPoolId", "Identifier"],
                "Deletes a resource server. After you delete a resource server, users can no longer generate access tokens with scopes that are associate with that resource server. Resource servers are associated with custom scopes and…",
            ),
        ),
        (
            "DeleteTerms",
            deferred_missing_binding(
                &["TermsId", "UserPoolId"],
                "Deletes the terms documents with the requested ID from your app client. Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API operation. For this operation, you must use IAM credentials…",
            ),
        ),
        (
            "DeleteUser",
            deferred_missing_binding(
                &["AccessToken"],
                "Deletes the profile of the currently signed-in user. A deleted user profile can no longer be used to sign in and can't be restored. Authorize this action with a signed-in user's access token. It must include the scope…",
            ),
        ),
        (
            "DeleteUserAttributes",
            deferred_missing_binding(
                &["UserAttributeNames", "AccessToken"],
                "Deletes attributes from the currently signed-in user. For example, your application can submit a request to this operation when a user wants to remove their birthdate attribute value. Authorize this action with a signed-in user's…",
            ),
        ),
        (
            "DeleteUserPool",
            deferred_missing_binding(
                &["UserPoolId"],
                "Deletes a user pool. After you delete a user pool, users can no longer sign in to any associated applications. When you delete a user pool, it's no longer visible or operational in your Amazon Web Services account. Amazon Cognito…",
            ),
        ),
        (
            "DeleteUserPoolClient",
            deferred_missing_binding(
                &["UserPoolId", "ClientId"],
                "Deletes a user pool app client. After you delete an app client, users can no longer sign in to the associated application.",
            ),
        ),
        (
            "DeleteUserPoolClientSecret",
            deferred_missing_binding(
                &["UserPoolId", "ClientId", "ClientSecretId"],
                "Deletes a specific client secret from a user pool app client. You cannot delete the last remaining secret for an app client.",
            ),
        ),
        (
            "DeleteUserPoolDomain",
            deferred_missing_binding(
                &["Domain", "UserPoolId"],
                "Given a user pool ID and domain identifier, deletes a user pool domain. After you delete a user pool domain, your managed login pages and authorization server are no longer available.",
            ),
        ),
        (
            "DeleteUserPoolReplica",
            deferred_missing_binding(
                &["UserPoolId", "RegionName"],
                "Deletes a secondary replica user pool. You can only delete replicas that are in the INACTIVE status. This operation must be called from the primary Region. Amazon Cognito evaluates Identity and Access Management (IAM) policies in…",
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
            "DescribeCIMDPolicy",
            deferred_missing_binding(
                &["UserPoolId", "CIMDPolicyId"],
                "Returns the configuration of a Client ID Metadata Document (CIMD) policy.",
            ),
        ),
        (
            "DescribeIdentityProvider",
            deferred_missing_binding(
                &["UserPoolId", "ProviderName"],
                "Given a user pool ID and identity provider (IdP) name, returns details about the IdP.",
            ),
        ),
        (
            "DescribeManagedLoginBranding",
            deferred_missing_binding(
                &["UserPoolId", "ManagedLoginBrandingId"],
                "Given the ID of a managed login branding style, returns detailed information about the style.",
            ),
        ),
        (
            "DescribeManagedLoginBrandingByClient",
            deferred_missing_binding(
                &["UserPoolId", "ClientId"],
                "Given the ID of a user pool app client, returns detailed information about the style assigned to the app client.",
            ),
        ),
        (
            "DescribePointInTimeRecovery",
            deferred_missing_binding(
                &["UserPoolId", "RestoreId"],
                "Returns details about a point-in-time recovery of a user pool, including its status and the point in time that it restores the user pool to.",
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
            "DescribeRiskConfiguration",
            deferred_missing_binding(
                &["UserPoolId"],
                "Given an app client or user pool ID where threat protection is configured, describes the risk configuration. This operation returns details about adaptive authentication, compromised credentials, and IP-address allow- and…",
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
            "DescribeUserPoolDomain",
            deferred_missing_binding(
                &["Domain"],
                "Given a user pool domain name, returns information about the domain configuration. This operation doesn't return results when you query a prefix domain in a secondary Region. Prefix domains are Region-specific and can only be…",
            ),
        ),
        (
            "ForgetDevice",
            deferred_missing_binding(
                &["DeviceKey"],
                "Given a device key, deletes a remembered device as the currently signed-in user. For more information about device authentication, see Working with user devices in your user pool . Authorize this action with a signed-in user's…",
            ),
        ),
        (
            "ForgotPassword",
            deferred_missing_binding(
                &["ClientId", "Username"],
                "Sends a password-reset confirmation code to the email address or phone number of the requested username. The message delivery method is determined by the user's available attributes and the AccountRecoverySetting configuration of…",
            ),
        ),
        (
            "GetCSVHeader",
            deferred_missing_binding(
                &["UserPoolId"],
                "Given a user pool ID, generates a comma-separated value (CSV) list populated with available user attributes in the user pool. This list is the header for the CSV file that determines the users in a user import job. Save the…",
            ),
        ),
        (
            "GetClientToken",
            deferred_missing_binding(
                &["ClientId", "Secret"],
                "Issues an access token for machine-to-machine (M2M) authorization. Your app client provides its client ID and secret, and receives an access token that authorizes requests to your resource servers. To use this operation, you must…",
            ),
        ),
        ("GetDerivedToken", denied(DenyReason::Secret)),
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
        (
            "GetLogDeliveryConfiguration",
            deferred_missing_binding(
                &["UserPoolId"],
                "Given a user pool ID, returns the logging configuration. User pools can export message-delivery error and threat-protection activity logs to external Amazon Web Services services. For more information, see Exporting user pool…",
            ),
        ),
        (
            "GetProvisionedLimit",
            deferred_missing_binding(
                &["LimitDefinition"],
                "Returns the current provisioned limit for a specific API category. Amazon Cognito evaluates Identity and Access Management (IAM) policies in requests for this API operation. For this operation, you must use IAM credentials to…",
            ),
        ),
        (
            "GetSigningCertificate",
            deferred_missing_binding(
                &["UserPoolId"],
                "Given a user pool ID, returns the signing certificate for SAML 2.0 federation. Issued certificates are valid for 10 years from the date of issue. Amazon Cognito issues and assigns a new signing certificate annually. This renewal…",
            ),
        ),
    ])
}

pub(super) fn part_2() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "GetTokensFromRefreshToken",
            deferred_missing_binding(
                &["RefreshToken", "ClientId"],
                "Given a refresh token, issues new ID, access, and optionally refresh tokens for the user who owns the submitted token. This operation issues a new refresh token and invalidates the original refresh token after an optional grace…",
            ),
        ),
        (
            "GetUICustomization",
            deferred_missing_binding(
                &["UserPoolId"],
                "Given a user pool ID or app client, returns information about classic hosted UI branding that you applied, if any. Returns user-pool level branding information if no app client branding is applied, or if you don't specify an app…",
            ),
        ),
        (
            "GetUser",
            deferred_missing_binding(
                &["AccessToken"],
                "Gets user attributes and and MFA settings for the currently signed-in user. Authorize this action with a signed-in user's access token. It must include the scope aws.cognito.signin.user.admin . Amazon Cognito doesn't evaluate…",
            ),
        ),
        (
            "GetUserAttributeVerificationCode",
            deferred_missing_binding(
                &["AccessToken", "AttributeName"],
                "Given an attribute name, sends a user attribute verification code for the specified attribute name to the currently signed-in user. Authorize this action with a signed-in user's access token. It must include the scope…",
            ),
        ),
        (
            "GetUserAuthFactors",
            deferred_missing_binding(
                &["AccessToken"],
                "Lists the authentication options for the currently signed-in user. Returns the following: The user's multi-factor authentication (MFA) preferences. The user's options for choice-based authentication with the USER_AUTH flow.…",
            ),
        ),
        (
            "GetUserPoolClientSessionConfiguration",
            deferred_missing_binding(
                &["UserPoolId", "ClientId"],
                "Retrieves the session configuration for a user pool app client. If you have never called SetUserPoolClientSessionConfiguration for the app client, this operation returns the default SSO session maximum validity of 60 minutes.",
            ),
        ),
        (
            "GetUserPoolMfaConfig",
            deferred_missing_binding(
                &["UserPoolId"],
                "Given a user pool ID, returns configuration for sign-in with WebAuthn authenticators and for multi-factor authentication (MFA). This operation describes the following: The WebAuthn relying party (RP) ID and user-verification…",
            ),
        ),
        (
            "GetUserPoolSessionConfiguration",
            deferred_missing_binding(
                &["UserPoolId"],
                "Retrieves the session tracking configuration for a user pool, including whether session tracking is enabled and the pool-wide maximum number of active token sessions for each user. If you have never called…",
            ),
        ),
        (
            "GlobalSignOut",
            deferred_missing_binding(
                &["AccessToken"],
                "Invalidates the identity, access, and refresh tokens that Amazon Cognito issued to a user. Call this operation when your user signs out of your app. This results in the following behavior. Amazon Cognito no longer accepts…",
            ),
        ),
        (
            "InitiateAuth",
            deferred_missing_binding(
                &["AuthFlow", "ClientId"],
                "Declares an authentication flow and initiates sign-in for a user in the Amazon Cognito user directory. Amazon Cognito might respond with an additional challenge or an AuthenticationResult that contains the outcome of a successful…",
            ),
        ),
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
            "ListUserPoolClientSecrets",
            deferred_missing_binding(
                &["UserPoolId", "ClientId"],
                "Lists all client secrets associated with a user pool app client. Returns metadata about the secrets. The response does not include pagination tokens as there are only 2 secrets at any given time and we return both with every…",
            ),
        ),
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
            "ListUserPoolReplicas",
            deferred_missing_binding(
                &["UserPoolId"],
                "Lists all replicas for a user pool, including both primary and secondary replicas. We recommend using pagination to ensure that the operation returns quickly and successfully. Amazon Cognito evaluates Identity and Access…",
            ),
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
            "ListUserSessions",
            deferred_missing_binding(
                &["AccessToken"],
                "Lists the active sessions for the currently signed-in user. Amazon Cognito authorizes this operation with the user's access token and returns all of the user's active sessions across every app client in the user pool, including…",
            ),
        ),
        (
            "ListUsers",
            deferred_missing_binding(
                &["UserPoolId"],
                "Given a user pool ID, returns a list of users and their basic details in a user pool. This operation is eventually consistent. You might experience a delay before results are up-to-date. To validate the existence or configuration…",
            ),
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
            "ResendConfirmationCode",
            deferred_missing_binding(
                &["ClientId", "Username"],
                "Resends the code that confirms a new account for a user who has signed up in your user pool. Amazon Cognito sends confirmation codes to the user attribute in the AutoVerifiedAttributes property of your user pool. When you prompt…",
            ),
        ),
        (
            "RespondToAuthChallenge",
            deferred_missing_binding(
                &["ClientId", "ChallengeName"],
                "Some API operations in a user pool generate a challenge, like a prompt for an MFA code, for device authentication that bypasses MFA, or for a custom authentication challenge. A RespondToAuthChallenge API request provides the…",
            ),
        ),
        (
            "RevokeToken",
            deferred_missing_binding(
                &["Token", "ClientId"],
                "Revokes all of the access tokens generated by, and at the same time as, the specified refresh token. After a token is revoked, you can't use the revoked token to access Amazon Cognito user APIs, or to authorize access to your…",
            ),
        ),
        (
            "RevokeUserSession",
            deferred_missing_binding(
                &["AccessToken", "SessionId"],
                "Revokes a specific session for the currently signed-in user. Amazon Cognito authorizes this operation with the user's access token, revokes all refresh and access tokens that are associated with the session, and deletes the…",
            ),
        ),
        (
            "SetLogDeliveryConfiguration",
            deferred_missing_binding(
                &["UserPoolId", "LogConfigurations"],
                "Sets up or modifies the logging configuration of a user pool. User pools can export user notification logs and, when threat protection is active, user-activity logs. For more information, see Exporting user pool logs .",
            ),
        ),
    ])
}

pub(super) fn part_3() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "SetRiskConfiguration",
            deferred_missing_binding(
                &["UserPoolId"],
                "Configures threat protection for a user pool or app client. Sets configuration for the following. Responses to risks with adaptive authentication Responses to vulnerable passwords with compromised-credentials detection…",
            ),
        ),
        (
            "SetUICustomization",
            deferred_missing_binding(
                &["UserPoolId"],
                "Configures UI branding settings for domains with the hosted UI (classic) branding version. Your user pool must have a domain. Configure a domain with . Set the default configuration for all clients with a ClientId of ALL . When…",
            ),
        ),
        (
            "SetUserMFAPreference",
            deferred_missing_binding(
                &["AccessToken"],
                "Set the user's multi-factor authentication (MFA) method preference, including which MFA factors are activated and if any are preferred. Only one factor can be set as preferred. The preferred MFA factor will be used to…",
            ),
        ),
        (
            "SetUserPoolClientSessionConfiguration",
            deferred_missing_binding(
                &["UserPoolId", "ClientId", "SSOSession"],
                "Sets the session configuration for a user pool app client. The configurable client-level setting is the maximum validity period for silent reuse of an SSO session. This operation performs a full replacement of the client-level…",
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
            "SetUserPoolSessionConfiguration",
            deferred_missing_binding(
                &["UserPoolId", "UserSessionTracking", "TokenSession"],
                "Enables or disables session tracking for a user pool, and sets the pool-wide maximum number of active token sessions that each user can have. This operation performs a full replacement of the pool-level session configuration;…",
            ),
        ),
        (
            "SetUserSettings",
            deferred_missing_binding(
                &["AccessToken", "MFAOptions"],
                "This action is no longer supported. You can use it to configure only SMS MFA. You can't use it to configure time-based one-time password (TOTP) software token or email MFA. Authorize this action with a signed-in user's access…",
            ),
        ),
        (
            "SignUp",
            deferred_missing_binding(
                &["ClientId", "Username"],
                "Registers a user with an app client and requests a user name, password, and user attributes in the user pool. Amazon Cognito doesn't evaluate Identity and Access Management (IAM) policies in requests for this API operation. For…",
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
            "StartWebAuthnRegistration",
            deferred_missing_binding(
                &["AccessToken"],
                "Requests credential creation options from your user pool for the currently signed-in user. Returns information about the user pool, the user profile, and authentication requirements. Users must provide this information in their…",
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
            "TagResource",
            deferred_missing_binding(
                &["ResourceArn", "Tags"],
                "Assigns a set of tags to an Amazon Cognito user pool. A tag is a label that you can use to categorize and manage user pools in different ways, such as by purpose, owner, environment, or other criteria. Each tag consists of a key…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceArn", "TagKeys"],
                "Given tag IDs that you previously assigned to a user pool, removes them.",
            ),
        ),
        (
            "UpdateAuthEventFeedback",
            deferred_missing_binding(
                &[
                    "UserPoolId",
                    "Username",
                    "EventId",
                    "FeedbackToken",
                    "FeedbackValue",
                ],
                "Provides the feedback for an authentication event generated by threat protection features. The user's response indicates that you think that the event either was from a valid user or was an unwanted authentication attempt. This…",
            ),
        ),
        (
            "UpdateDeviceStatus",
            deferred_missing_binding(
                &["AccessToken", "DeviceKey"],
                "Updates the status of a the currently signed-in user's device so that it is marked as remembered or not remembered for the purpose of device authentication. Device authentication is a \"remember me\" mechanism that silently…",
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
            "UpdateIdentityProvider",
            deferred_missing_binding(
                &["UserPoolId", "ProviderName"],
                "Modifies the configuration and trust relationship between a third-party identity provider (IdP) and a user pool. Amazon Cognito accepts sign-in with third-party identity providers through managed login and OIDC relying-party…",
            ),
        ),
        (
            "UpdateManagedLoginBranding",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ManagedLoginBranding; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Configures the branding settings for a user pool style. This operation is the programmatic option for the configuration of a style in the branding editor. Provides values for UI customization in a Settings JSON object and image…",
            ),
        ),
        (
            "UpdateProvisionedLimit",
            deferred_missing_binding(
                &["LimitDefinition", "RequestedLimitValue"],
                "Sets the provisioned limit for a specific API category. The value must be between the default limit and your account-level maximum limit in Service Quotas. Managed login user pools don't support adjustments to the…",
            ),
        ),
        (
            "UpdateResourceServer",
            deferred_missing_binding(
                &["UserPoolId", "Identifier", "Name"],
                "Updates the name and scopes of a resource server. All other fields are read-only. For more information about resource servers, see Access control with resource servers . If you don't provide a value for an attribute, it is set to…",
            ),
        ),
        (
            "UpdateTerms",
            deferred_missing_binding(
                &["TermsId", "UserPoolId"],
                "Modifies existing terms documents for the requested app client. When Terms and conditions and Privacy policy documents are configured, the app client displays links to them in the sign-up page of managed login for the app client.…",
            ),
        ),
        (
            "UpdateUserAttributes",
            deferred_missing_binding(
                &["UserAttributes", "AccessToken"],
                "Updates the currently signed-in user's attributes. To delete an attribute from the user, submit the attribute in your API request with a blank value. For custom attributes, you must add a custom: prefix to the attribute name, for…",
            ),
        ),
        (
            "UpdateUserPool",
            deferred_missing_binding(
                &["UserPoolId"],
                "Updates the configuration of a user pool. To avoid setting parameters to Amazon Cognito defaults, construct this API request to pass the existing configuration of your user pool, modified to include the changes that you want to…",
            ),
        ),
        (
            "UpdateUserPoolClient",
            deferred_missing_binding(
                &["UserPoolId", "ClientId"],
                "Given a user pool app client ID, updates the configuration. To avoid setting parameters to Amazon Cognito defaults, construct this API request to pass the existing configuration of your app client, modified to include the changes…",
            ),
        ),
        (
            "UpdateUserPoolDomain",
            deferred_missing_binding(
                &["Domain", "UserPoolId"],
                "A user pool domain hosts managed login, an authorization server and web server for authentication in your application. This operation updates the branding version for user pool domains between 1 for hosted UI (classic) and 2 for…",
            ),
        ),
        (
            "UpdateUserPoolReplica",
            deferred_missing_binding(
                &["UserPoolId", "RegionName", "Status"],
                "Updates replica-specific settings for a user pool replica. You can modify the status to activate or deactivate the replica. This request can be made in both primary and secondary regions of the user pool. Amazon Cognito evaluates…",
            ),
        ),
        (
            "VerifySoftwareToken",
            deferred_missing_binding(
                &["UserCode"],
                "Registers the current user's time-based one-time password (TOTP) authenticator with a code generated in their authenticator app from a private key that's supplied by your user pool. Marks the user's software token MFA status as…",
            ),
        ),
        (
            "VerifyUserAttribute",
            deferred_missing_binding(
                &["AccessToken", "AttributeName", "Code"],
                "Submits a verification code for a signed-in user who has added or changed a value of an auto-verified attribute. When successful, the user's attribute becomes verified and the attribute email_verified or phone_number_verified…",
            ),
        ),
    ])
}
