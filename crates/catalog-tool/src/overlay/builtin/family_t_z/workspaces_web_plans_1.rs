use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "GetBrowserSettings",
        "browserSettings",
        "browserSettingsArn",
        None,
        &["browserSettingsArn", "browserPolicy", "customerManagedKey"],
    )
    .bind(&[BindingSpec::From(
        "browserSettingsArn",
        "ListBrowserSettings",
        "browserSettingsArn",
    )]),
    Row::arn(
        "GetDataProtectionSettings",
        "dataProtectionSettings",
        "dataProtectionSettingsArn",
        None,
        &[
            "dataProtectionSettingsArn",
            "displayName",
            "description",
            "customerManagedKey",
        ],
    )
    .bind(&[BindingSpec::From(
        "dataProtectionSettingsArn",
        "ListDataProtectionSettings",
        "dataProtectionSettingsArn",
    )]),
    Row::arn(
        "GetIpAccessSettings",
        "ipAccessSettings",
        "ipAccessSettingsArn",
        None,
        &[
            "ipAccessSettingsArn",
            "displayName",
            "description",
            "customerManagedKey",
        ],
    )
    .bind(&[BindingSpec::From(
        "ipAccessSettingsArn",
        "ListIpAccessSettings",
        "ipAccessSettingsArn",
    )]),
    Row::arn(
        "GetNetworkSettings",
        "networkSettings",
        "networkSettingsArn",
        None,
        &["networkSettingsArn", "vpcId"],
    )
    .bind(&[BindingSpec::From(
        "networkSettingsArn",
        "ListNetworkSettings",
        "networkSettingsArn",
    )]),
    Row::arn(
        "GetPortal",
        "portal",
        "portalArn",
        None,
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
    )
    .bind(&[BindingSpec::From("portalArn", "ListPortals", "portalArn")]),
    Row::arn(
        "GetPortalServiceProviderMetadata",
        "$",
        "portalArn",
        None,
        &["portalArn", "serviceProviderSamlMetadata"],
    )
    .bind(&[BindingSpec::From("portalArn", "ListPortals", "portalArn")]),
    Row::arn(
        "GetSessionLogger",
        "sessionLogger",
        "sessionLoggerArn",
        None,
        &["sessionLoggerArn", "customerManagedKey", "displayName"],
    )
    .bind(&[BindingSpec::From(
        "sessionLoggerArn",
        "ListSessionLoggers",
        "sessionLoggerArn",
    )]),
    Row::arn(
        "GetTrustStore",
        "trustStore",
        "trustStoreArn",
        None,
        &["trustStoreArn"],
    )
    .bind(&[BindingSpec::From(
        "trustStoreArn",
        "ListTrustStores",
        "trustStoreArn",
    )]),
    Row::arn(
        "GetUserAccessLoggingSettings",
        "userAccessLoggingSettings",
        "userAccessLoggingSettingsArn",
        None,
        &["userAccessLoggingSettingsArn", "kinesisStreamArn"],
    )
    .bind(&[BindingSpec::From(
        "userAccessLoggingSettingsArn",
        "ListUserAccessLoggingSettings",
        "userAccessLoggingSettingsArn",
    )]),
    Row::arn(
        "GetUserSettings",
        "userSettings",
        "userSettingsArn",
        None,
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
    )
    .bind(&[BindingSpec::From(
        "userSettingsArn",
        "ListUserSettings",
        "userSettingsArn",
    )]),
    Row::arn(
        "ListBrowserSettings",
        "browserSettings",
        "browserSettingsArn",
        Some(("nextToken", "nextToken")),
        &["browserSettingsArn"],
    )
    .page(100),
    Row::arn(
        "ListDataProtectionSettings",
        "dataProtectionSettings",
        "dataProtectionSettingsArn",
        Some(("nextToken", "nextToken")),
        &["dataProtectionSettingsArn", "displayName", "description"],
    )
    .page(100),
    Row::arn(
        "ListIdentityProviders",
        "identityProviders",
        "identityProviderArn",
        Some(("nextToken", "nextToken")),
        &[
            "identityProviderArn",
            "identityProviderName",
            "identityProviderType",
        ],
    )
    .bind(&[BindingSpec::From("portalArn", "ListPortals", "portalArn")])
    .page(100),
    Row::arn(
        "ListIpAccessSettings",
        "ipAccessSettings",
        "ipAccessSettingsArn",
        Some(("nextToken", "nextToken")),
        &["ipAccessSettingsArn", "displayName", "description"],
    )
    .page(100),
    Row::arn(
        "ListNetworkSettings",
        "networkSettings",
        "networkSettingsArn",
        Some(("nextToken", "nextToken")),
        &["networkSettingsArn", "vpcId"],
    )
    .page(100),
    Row::arn(
        "ListPortals",
        "portals",
        "portalArn",
        Some(("nextToken", "nextToken")),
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
    )
    .page(100),
    Row::arn(
        "ListSessionLoggers",
        "sessionLoggers",
        "sessionLoggerArn",
        Some(("nextToken", "nextToken")),
        &["sessionLoggerArn", "displayName"],
    )
    .page(100),
    Row::arn(
        "ListTrustStores",
        "trustStores",
        "trustStoreArn",
        Some(("nextToken", "nextToken")),
        &["trustStoreArn"],
    )
    .page(100),
    Row::arn(
        "ListUserAccessLoggingSettings",
        "userAccessLoggingSettings",
        "userAccessLoggingSettingsArn",
        Some(("nextToken", "nextToken")),
        &["userAccessLoggingSettingsArn", "kinesisStreamArn"],
    )
    .page(100),
    Row::arn(
        "ListUserSettings",
        "userSettings",
        "userSettingsArn",
        Some(("nextToken", "nextToken")),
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
    )
    .page(100),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
