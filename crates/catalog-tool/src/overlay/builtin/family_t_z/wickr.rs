use super::{reviewed, wickr_plans_1};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "wickr",
        vec![
            ("GetNetwork", wickr_plans_1::get_network()?),
            ("ListNetworks", wickr_plans_1::list_networks()?),
        ],
        &[
            (
                DenyReason::Mutating,
                &[
                    "BatchCreateUser",
                    "BatchDeleteUser",
                    "CreateBot",
                    "CreateDataRetentionBot",
                    "CreateDataRetentionBotChallenge",
                    "CreateNetwork",
                    "CreateSecurityGroup",
                    "DeleteBot",
                    "DeleteDataRetentionBot",
                    "DeleteNetwork",
                    "DeleteSecurityGroup",
                    "RegisterOidcConfig",
                    "RegisterOidcConfigTest",
                    "RegisterOpentdfConfig",
                    "UpdateBot",
                    "UpdateDataRetention",
                    "UpdateGuestUser",
                    "UpdateNetwork",
                    "UpdateNetworkSettings",
                    "UpdateSecurityGroup",
                    "UpdateUser",
                ],
            ),
            (DenyReason::Secret, &["GetOidcInfo", "GetOpentdfConfig"]),
        ],
        &[
            (
                "Missing executable inventory binding for networkId, unames: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["BatchLookupUserUname"],
            ),
            (
                "Missing executable inventory binding for networkId, userIds: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["BatchReinviteUser"],
            ),
            (
                "Missing executable inventory binding for networkId, userId, appIds: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["BatchResetDevicesForUser"],
            ),
            (
                "Missing executable inventory binding for networkId, suspend, userIds: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["BatchToggleUserSuspendStatus"],
            ),
            (
                "Missing executable inventory binding for networkId, botId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetBot"],
            ),
            (
                "Missing executable inventory binding for networkId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &[
                    "GetBotsCount",
                    "GetDataRetentionBot",
                    "GetGuestUserHistoryCount",
                    "GetNetworkSettings",
                    "GetUsersCount",
                    "ListBlockedGuestUsers",
                    "ListBots",
                    "ListGuestUsers",
                    "ListSecurityGroups",
                    "ListUsers",
                ],
            ),
            (
                "Missing executable inventory binding for networkId, groupId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetSecurityGroup", "ListSecurityGroupUsers"],
            ),
            (
                "Missing executable inventory binding for networkId, userId: required parent identifiers or request predicates are not present together in a reviewed enumeration item.",
                &["GetUser", "ListDevicesForUser"],
            ),
        ],
    )
}
