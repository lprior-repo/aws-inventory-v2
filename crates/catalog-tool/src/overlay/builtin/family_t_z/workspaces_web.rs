use super::{Policy, reviewed, workspaces_web_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "workspaces-web",
        workspaces_web_plans_1::plans()?,
        &[
            (
                "AssociateBrowserSettings AssociateDataProtectionSettings AssociateIpAccessSettings AssociateNetworkSettings AssociateSessionLogger AssociateTrustStore AssociateUserAccessLoggingSettings AssociateUserSettings CreateBrowserSettings CreateDataProtectionSettings CreateIdentityProvider CreateIpAccessSettings CreateNetworkSettings CreatePortal CreateSessionLogger CreateTrustStore CreateUserAccessLoggingSettings CreateUserSettings DeleteBrowserSettings DeleteDataProtectionSettings DeleteIdentityProvider DeleteIpAccessSettings DeleteNetworkSettings DeletePortal DeleteSessionLogger DeleteTrustStore DeleteUserAccessLoggingSettings DeleteUserSettings DisassociateBrowserSettings DisassociateDataProtectionSettings DisassociateIpAccessSettings DisassociateNetworkSettings DisassociateSessionLogger DisassociateTrustStore DisassociateUserAccessLoggingSettings DisassociateUserSettings TagResource UntagResource UpdateBrowserSettings UpdateDataProtectionSettings UpdateIdentityProvider UpdateIpAccessSettings UpdateNetworkSettings UpdatePortal UpdateSessionLogger UpdateTrustStore UpdateUserAccessLoggingSettings UpdateUserSettings",
                Policy::Mutating,
            ),
            ("GetIdentityProvider", Policy::Secret),
            (
                "ExpireSession GetSession",
                Policy::Missing("portalId, sessionId"),
            ),
            (
                "GetTrustStoreCertificate",
                Policy::Missing("trustStoreArn, thumbprint"),
            ),
            ("ListSessions", Policy::Missing("portalId")),
            ("ListTagsForResource", Policy::TagOnly),
            (
                "ListTrustStoreCertificates",
                Policy::Missing("trustStoreArn"),
            ),
        ],
    )
}
