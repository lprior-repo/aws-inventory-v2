use super::rows::{BindingSpec, NEXT_LOWER, Row};

const ROWS: &[Row] = plans! {
    GetNetwork => "$", Arn("networkArn"), NETWORK_FIELDS,
        bindings: &[BindingSpec::same("networkId", "ListNetworks")];
    ListNetworks => "networks", Arn("networkArn"), NETWORK_FIELDS, tokens: NEXT_LOWER,
        page_size: Some(100);
};

reviewed_service! {
    "wickr", ROWS;
    Mutating => "BatchCreateUser BatchDeleteUser CreateBot CreateDataRetentionBot CreateDataRetentionBotChallenge CreateNetwork CreateSecurityGroup DeleteBot DeleteDataRetentionBot DeleteNetwork DeleteSecurityGroup RegisterOidcConfig RegisterOidcConfigTest RegisterOpentdfConfig UpdateBot UpdateDataRetention UpdateGuestUser UpdateNetwork UpdateNetworkSettings UpdateSecurityGroup UpdateUser";
    Secret => "GetOidcInfo GetOpentdfConfig";
    Missing("networkId, unames") => "BatchLookupUserUname";
    Missing("networkId, userIds") => "BatchReinviteUser";
    Missing("networkId, userId, appIds") => "BatchResetDevicesForUser";
    Missing("networkId, suspend, userIds") => "BatchToggleUserSuspendStatus";
    Missing("networkId, botId") => "GetBot";
    Missing("networkId") => "GetBotsCount GetDataRetentionBot GetGuestUserHistoryCount GetNetworkSettings GetUsersCount ListBlockedGuestUsers ListBots ListGuestUsers ListSecurityGroups ListUsers";
    Missing("networkId, groupId") => "GetSecurityGroup ListSecurityGroupUsers";
    Missing("networkId, userId") => "GetUser ListDevicesForUser";
}

const NETWORK_FIELDS: &[&str] = &[
    "networkId",
    "networkName",
    "accessLevel",
    "awsAccountId",
    "networkArn",
    "standing",
    "freeTrialExpiration",
    "migrationState",
    "encryptionKeyArn",
];
