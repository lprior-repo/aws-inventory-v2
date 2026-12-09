use super::{bind, extra_plans, inventory, path, paths, regional_arn, reviewed, token};
use crate::{
    classes::DenyReason,
    overlay::{Identity, NameError, OperationOverlay, Scope, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workspaces-web",
        vec![
            (
                "GetBrowserSettings",
                get_plan(
                    "browserSettings",
                    "browserSettingsArn",
                    "ListBrowserSettings",
                    &["browserSettingsArn", "browserPolicy", "customerManagedKey"],
                )?,
            ),
            (
                "GetDataProtectionSettings",
                get_plan(
                    "dataProtectionSettings",
                    "dataProtectionSettingsArn",
                    "ListDataProtectionSettings",
                    &[
                        "dataProtectionSettingsArn",
                        "displayName",
                        "description",
                        "customerManagedKey",
                    ],
                )?,
            ),
            (
                "GetIpAccessSettings",
                get_plan(
                    "ipAccessSettings",
                    "ipAccessSettingsArn",
                    "ListIpAccessSettings",
                    &[
                        "ipAccessSettingsArn",
                        "displayName",
                        "description",
                        "customerManagedKey",
                    ],
                )?,
            ),
            (
                "GetNetworkSettings",
                get_plan(
                    "networkSettings",
                    "networkSettingsArn",
                    "ListNetworkSettings",
                    &["networkSettingsArn", "vpcId"],
                )?,
            ),
            (
                "GetPortal",
                get_plan(
                    "portal",
                    "portalArn",
                    "ListPortals",
                    &[
                        "portalArn",
                        "rendererType",
                        "browserType",
                        "portalStatus",
                        "portalEndpoint",
                        "displayName",
                        "browserSettingsArn",
                        "dataProtectionSettingsArn",
                        "userSettingsArn",
                        "networkSettingsArn",
                        "sessionLoggerArn",
                        "trustStoreArn",
                        "statusReason",
                        "userAccessLoggingSettingsArn",
                        "authenticationType",
                        "ipAccessSettingsArn",
                        "customerManagedKey",
                        "instanceType",
                        "maxConcurrentSessions",
                        "portalCustomDomain",
                    ],
                )?,
            ),
            (
                "GetPortalServiceProviderMetadata",
                extra_plans::get_portal_service_provider_metadata()?,
            ),
            (
                "GetSessionLogger",
                get_plan(
                    "sessionLogger",
                    "sessionLoggerArn",
                    "ListSessionLoggers",
                    &["sessionLoggerArn", "customerManagedKey", "displayName"],
                )?,
            ),
            (
                "GetTrustStore",
                get_plan(
                    "trustStore",
                    "trustStoreArn",
                    "ListTrustStores",
                    &["trustStoreArn"],
                )?,
            ),
            (
                "GetUserAccessLoggingSettings",
                get_plan(
                    "userAccessLoggingSettings",
                    "userAccessLoggingSettingsArn",
                    "ListUserAccessLoggingSettings",
                    &["userAccessLoggingSettingsArn", "kinesisStreamArn"],
                )?,
            ),
            (
                "GetUserSettings",
                get_plan(
                    "userSettings",
                    "userSettingsArn",
                    "ListUserSettings",
                    &[
                        "userSettingsArn",
                        "copyAllowed",
                        "pasteAllowed",
                        "downloadAllowed",
                        "uploadAllowed",
                        "printAllowed",
                        "disconnectTimeoutInMinutes",
                        "idleDisconnectTimeoutInMinutes",
                        "customerManagedKey",
                        "deepLinkAllowed",
                        "webAuthnAllowed",
                    ],
                )?,
            ),
            (
                "ListBrowserSettings",
                list_plan(
                    "browserSettings",
                    "browserSettingsArn",
                    &["browserSettingsArn"],
                )?,
            ),
            (
                "ListDataProtectionSettings",
                list_plan(
                    "dataProtectionSettings",
                    "dataProtectionSettingsArn",
                    &["dataProtectionSettingsArn", "displayName", "description"],
                )?,
            ),
            ("ListIdentityProviders", list_identity_providers()?),
            (
                "ListIpAccessSettings",
                list_plan(
                    "ipAccessSettings",
                    "ipAccessSettingsArn",
                    &["ipAccessSettingsArn", "displayName", "description"],
                )?,
            ),
            (
                "ListNetworkSettings",
                list_plan(
                    "networkSettings",
                    "networkSettingsArn",
                    &["networkSettingsArn", "vpcId"],
                )?,
            ),
            (
                "ListPortals",
                list_plan(
                    "portals",
                    "portalArn",
                    &[
                        "portalArn",
                        "rendererType",
                        "browserType",
                        "portalStatus",
                        "portalEndpoint",
                        "displayName",
                        "browserSettingsArn",
                        "dataProtectionSettingsArn",
                        "userSettingsArn",
                        "networkSettingsArn",
                        "sessionLoggerArn",
                        "trustStoreArn",
                        "userAccessLoggingSettingsArn",
                        "authenticationType",
                        "ipAccessSettingsArn",
                        "instanceType",
                        "maxConcurrentSessions",
                        "portalCustomDomain",
                    ],
                )?,
            ),
            (
                "ListSessionLoggers",
                list_plan(
                    "sessionLoggers",
                    "sessionLoggerArn",
                    &["sessionLoggerArn", "displayName"],
                )?,
            ),
            (
                "ListTrustStores",
                list_plan("trustStores", "trustStoreArn", &["trustStoreArn"])?,
            ),
            (
                "ListUserAccessLoggingSettings",
                list_plan(
                    "userAccessLoggingSettings",
                    "userAccessLoggingSettingsArn",
                    &["userAccessLoggingSettingsArn", "kinesisStreamArn"],
                )?,
            ),
            (
                "ListUserSettings",
                list_plan(
                    "userSettings",
                    "userSettingsArn",
                    &[
                        "userSettingsArn",
                        "copyAllowed",
                        "pasteAllowed",
                        "downloadAllowed",
                        "uploadAllowed",
                        "printAllowed",
                        "disconnectTimeoutInMinutes",
                        "idleDisconnectTimeoutInMinutes",
                        "deepLinkAllowed",
                        "webAuthnAllowed",
                    ],
                )?,
            ),
        ],
        &[
            (
                DenyReason::Mutating,
                &[
                    "AssociateBrowserSettings",
                    "AssociateDataProtectionSettings",
                    "AssociateIpAccessSettings",
                    "AssociateNetworkSettings",
                    "AssociateSessionLogger",
                    "AssociateTrustStore",
                    "AssociateUserAccessLoggingSettings",
                    "AssociateUserSettings",
                    "CreateBrowserSettings",
                    "CreateDataProtectionSettings",
                    "CreateIdentityProvider",
                    "CreateIpAccessSettings",
                    "CreateNetworkSettings",
                    "CreatePortal",
                    "CreateSessionLogger",
                    "CreateTrustStore",
                    "CreateUserAccessLoggingSettings",
                    "CreateUserSettings",
                    "DeleteBrowserSettings",
                    "DeleteDataProtectionSettings",
                    "DeleteIdentityProvider",
                    "DeleteIpAccessSettings",
                    "DeleteNetworkSettings",
                    "DeletePortal",
                    "DeleteSessionLogger",
                    "DeleteTrustStore",
                    "DeleteUserAccessLoggingSettings",
                    "DeleteUserSettings",
                    "DisassociateBrowserSettings",
                    "DisassociateDataProtectionSettings",
                    "DisassociateIpAccessSettings",
                    "DisassociateNetworkSettings",
                    "DisassociateSessionLogger",
                    "DisassociateTrustStore",
                    "DisassociateUserAccessLoggingSettings",
                    "DisassociateUserSettings",
                    "TagResource",
                    "UntagResource",
                    "UpdateBrowserSettings",
                    "UpdateDataProtectionSettings",
                    "UpdateIdentityProvider",
                    "UpdateIpAccessSettings",
                    "UpdateNetworkSettings",
                    "UpdatePortal",
                    "UpdateSessionLogger",
                    "UpdateTrustStore",
                    "UpdateUserAccessLoggingSettings",
                    "UpdateUserSettings",
                ],
            ),
            (DenyReason::Secret, &["GetIdentityProvider"]),
        ],
        &[
            (
                "Missing executable inventory binding for portalId, sessionId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ExpireSession", "GetSession"],
            ),
            (
                "Missing executable inventory binding for trustStoreArn, thumbprint: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetTrustStoreCertificate"],
            ),
            (
                "Missing executable inventory binding for portalId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ListSessions"],
            ),
            (
                "Tag-only response omits the resource identity; the runtime does not yet merge bound-parent identity into complete tag-only observations.",
                &["ListTagsForResource"],
            ),
            (
                "Missing executable inventory binding for trustStoreArn: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["ListTrustStoreCertificates"],
            ),
        ],
    )
}

fn get_plan(
    items: &str,
    arn: &str,
    parent: &str,
    queryable: &[&str],
) -> Result<OperationOverlay, NameError> {
    let mut operation = regional_arn(items, arn)?;
    operation.queryable = paths(queryable)?;
    bind(&mut operation, arn, parent, arn)?;
    Ok(operation)
}

fn list_plan(items: &str, arn: &str, queryable: &[&str]) -> Result<OperationOverlay, NameError> {
    let mut operation = inventory(
        items,
        Identity::Arn(path(arn)?),
        token("nextToken", "nextToken")?,
        Scope::Region,
    )?;
    operation.queryable = paths(queryable)?;
    operation.page_size = Some(100);
    Ok(operation)
}

fn list_identity_providers() -> Result<OperationOverlay, NameError> {
    let mut operation = list_plan(
        "identityProviders",
        "identityProviderArn",
        &[
            "identityProviderArn",
            "identityProviderName",
            "identityProviderType",
        ],
    )?;
    bind(&mut operation, "portalArn", "ListPortals", "portalArn")?;
    Ok(operation)
}
