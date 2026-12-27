use super::rows::{BindingSpec, NEXT_LOWER, Row};

const ROWS: &[Row] = plans! {
    GetBrowserSettings => "browserSettings", Arn("browserSettingsArn"),
        &["browserSettingsArn", "browserPolicy", "customerManagedKey"],
        bindings: &[BindingSpec::same("browserSettingsArn", "ListBrowserSettings")];
    GetDataProtectionSettings => "dataProtectionSettings", Arn("dataProtectionSettingsArn"),
        &["dataProtectionSettingsArn", "displayName", "description", "customerManagedKey"],
        bindings: &[BindingSpec::same("dataProtectionSettingsArn", "ListDataProtectionSettings")];
    GetIpAccessSettings => "ipAccessSettings", Arn("ipAccessSettingsArn"),
        &["ipAccessSettingsArn", "displayName", "description", "customerManagedKey"],
        bindings: &[BindingSpec::same("ipAccessSettingsArn", "ListIpAccessSettings")];
    GetNetworkSettings => "networkSettings", Arn("networkSettingsArn"), &["networkSettingsArn", "vpcId"],
        bindings: &[BindingSpec::same("networkSettingsArn", "ListNetworkSettings")];
    GetPortal => "portal", Arn("portalArn"),
        &[
            "portalArn", "rendererType", "browserType", "portalStatus", "portalEndpoint", "displayName",
            "browserSettingsArn", "dataProtectionSettingsArn", "userSettingsArn", "networkSettingsArn",
            "sessionLoggerArn", "trustStoreArn", "statusReason", "userAccessLoggingSettingsArn",
            "authenticationType", "ipAccessSettingsArn", "customerManagedKey", "instanceType",
            "maxConcurrentSessions", "portalCustomDomain",
        ], bindings: &[BindingSpec::same("portalArn", "ListPortals")];
    GetPortalServiceProviderMetadata => "$", Arn("portalArn"),
        &["portalArn", "serviceProviderSamlMetadata"],
        bindings: &[BindingSpec::same("portalArn", "ListPortals")];
    GetSessionLogger => "sessionLogger", Arn("sessionLoggerArn"),
        &["sessionLoggerArn", "customerManagedKey", "displayName"],
        bindings: &[BindingSpec::same("sessionLoggerArn", "ListSessionLoggers")];
    GetTrustStore => "trustStore", Arn("trustStoreArn"), &["trustStoreArn"],
        bindings: &[BindingSpec::same("trustStoreArn", "ListTrustStores")];
    GetUserAccessLoggingSettings => "userAccessLoggingSettings", Arn("userAccessLoggingSettingsArn"),
        USER_ACCESS_LOGGING_SETTINGS_FIELDS,
        bindings: &[BindingSpec::same("userAccessLoggingSettingsArn", "ListUserAccessLoggingSettings")];
    GetUserSettings => "userSettings", Arn("userSettingsArn"),
        &[
            "userSettingsArn", "copyAllowed", "pasteAllowed", "downloadAllowed", "uploadAllowed",
            "printAllowed", "disconnectTimeoutInMinutes", "idleDisconnectTimeoutInMinutes",
            "customerManagedKey", "deepLinkAllowed", "webAuthnAllowed",
        ], bindings: &[BindingSpec::same("userSettingsArn", "ListUserSettings")];
    ListBrowserSettings => "browserSettings", Arn("browserSettingsArn"), &["browserSettingsArn"],
        tokens: NEXT_LOWER, page_size: Some(100);
    ListDataProtectionSettings => "dataProtectionSettings", Arn("dataProtectionSettingsArn"),
        &["dataProtectionSettingsArn", "displayName", "description"], tokens: NEXT_LOWER,
        page_size: Some(100);
    ListIdentityProviders => "identityProviders", Arn("identityProviderArn"),
        &["identityProviderArn", "identityProviderName", "identityProviderType"], tokens: NEXT_LOWER,
        page_size: Some(100), bindings: &[BindingSpec::same("portalArn", "ListPortals")];
    ListIpAccessSettings => "ipAccessSettings", Arn("ipAccessSettingsArn"),
        &["ipAccessSettingsArn", "displayName", "description"], tokens: NEXT_LOWER, page_size: Some(100);
    ListNetworkSettings => "networkSettings", Arn("networkSettingsArn"), &["networkSettingsArn", "vpcId"],
        tokens: NEXT_LOWER, page_size: Some(100);
    ListPortals => "portals", Arn("portalArn"),
        &[
            "portalArn", "rendererType", "browserType", "portalStatus", "portalEndpoint", "displayName",
            "browserSettingsArn", "dataProtectionSettingsArn", "userSettingsArn", "networkSettingsArn",
            "sessionLoggerArn", "trustStoreArn", "userAccessLoggingSettingsArn", "authenticationType",
            "ipAccessSettingsArn", "instanceType", "maxConcurrentSessions", "portalCustomDomain",
        ], tokens: NEXT_LOWER, page_size: Some(100);
    ListSessionLoggers => "sessionLoggers", Arn("sessionLoggerArn"), &["sessionLoggerArn", "displayName"],
        tokens: NEXT_LOWER, page_size: Some(100);
    ListTrustStores => "trustStores", Arn("trustStoreArn"), &["trustStoreArn"], tokens: NEXT_LOWER,
        page_size: Some(100);
    ListUserAccessLoggingSettings => "userAccessLoggingSettings", Arn("userAccessLoggingSettingsArn"),
        USER_ACCESS_LOGGING_SETTINGS_FIELDS, tokens: NEXT_LOWER, page_size: Some(100);
    ListUserSettings => "userSettings", Arn("userSettingsArn"),
        &[
            "userSettingsArn", "copyAllowed", "pasteAllowed", "downloadAllowed", "uploadAllowed",
            "printAllowed", "disconnectTimeoutInMinutes", "idleDisconnectTimeoutInMinutes",
            "deepLinkAllowed", "webAuthnAllowed",
        ], tokens: NEXT_LOWER, page_size: Some(100);
};

reviewed_service! {
    "workspaces-web", ROWS;
    Mutating => "AssociateBrowserSettings AssociateDataProtectionSettings AssociateIpAccessSettings AssociateNetworkSettings AssociateSessionLogger AssociateTrustStore AssociateUserAccessLoggingSettings AssociateUserSettings CreateBrowserSettings CreateDataProtectionSettings CreateIdentityProvider CreateIpAccessSettings CreateNetworkSettings CreatePortal CreateSessionLogger CreateTrustStore CreateUserAccessLoggingSettings CreateUserSettings DeleteBrowserSettings DeleteDataProtectionSettings DeleteIdentityProvider DeleteIpAccessSettings DeleteNetworkSettings DeletePortal DeleteSessionLogger DeleteTrustStore DeleteUserAccessLoggingSettings DeleteUserSettings DisassociateBrowserSettings DisassociateDataProtectionSettings DisassociateIpAccessSettings DisassociateNetworkSettings DisassociateSessionLogger DisassociateTrustStore DisassociateUserAccessLoggingSettings DisassociateUserSettings TagResource UntagResource UpdateBrowserSettings UpdateDataProtectionSettings UpdateIdentityProvider UpdateIpAccessSettings UpdateNetworkSettings UpdatePortal UpdateSessionLogger UpdateTrustStore UpdateUserAccessLoggingSettings UpdateUserSettings";
    Secret => "GetIdentityProvider";
    Missing("portalId, sessionId") => "ExpireSession GetSession";
    Missing("trustStoreArn, thumbprint") => "GetTrustStoreCertificate";
    Missing("portalId") => "ListSessions";
    TagOnly => "ListTagsForResource";
    Missing("trustStoreArn") => "ListTrustStoreCertificates";
}

const USER_ACCESS_LOGGING_SETTINGS_FIELDS: &[&str] =
    &["userAccessLoggingSettingsArn", "kinesisStreamArn"];
