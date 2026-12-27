use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "wickr",
        super::rows::compiled(super::wickr_plans_1::ROWS)?,
        &[
            (
                "BatchCreateUser BatchDeleteUser CreateBot CreateDataRetentionBot CreateDataRetentionBotChallenge CreateNetwork CreateSecurityGroup DeleteBot DeleteDataRetentionBot DeleteNetwork DeleteSecurityGroup RegisterOidcConfig RegisterOidcConfigTest RegisterOpentdfConfig UpdateBot UpdateDataRetention UpdateGuestUser UpdateNetwork UpdateNetworkSettings UpdateSecurityGroup UpdateUser",
                Policy::Mutating,
            ),
            ("GetOidcInfo GetOpentdfConfig", Policy::Secret),
            ("BatchLookupUserUname", Policy::Missing("networkId, unames")),
            ("BatchReinviteUser", Policy::Missing("networkId, userIds")),
            (
                "BatchResetDevicesForUser",
                Policy::Missing("networkId, userId, appIds"),
            ),
            (
                "BatchToggleUserSuspendStatus",
                Policy::Missing("networkId, suspend, userIds"),
            ),
            ("GetBot", Policy::Missing("networkId, botId")),
            (
                "GetBotsCount GetDataRetentionBot GetGuestUserHistoryCount GetNetworkSettings GetUsersCount ListBlockedGuestUsers ListBots ListGuestUsers ListSecurityGroups ListUsers",
                Policy::Missing("networkId"),
            ),
            (
                "GetSecurityGroup ListSecurityGroupUsers",
                Policy::Missing("networkId, groupId"),
            ),
            (
                "GetUser ListDevicesForUser",
                Policy::Missing("networkId, userId"),
            ),
        ],
    )
}
