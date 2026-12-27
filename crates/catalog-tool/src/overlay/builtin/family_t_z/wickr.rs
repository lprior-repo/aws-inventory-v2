use super::{Policy, reviewed, wickr_plans_1};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "wickr",
        vec![
            ("GetNetwork", wickr_plans_1::get_network()?),
            ("ListNetworks", wickr_plans_1::list_networks()?),
        ],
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
