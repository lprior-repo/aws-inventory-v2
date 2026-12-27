use super::rows::{BindingSpec, NEXT_LOWER, Row};

pub(super) const ROWS: &[Row] = plans! {
    GetNetwork => "$", Arn("networkArn"), NETWORK_FIELDS,
        bindings: &[BindingSpec::same("networkId", "ListNetworks")];
    ListNetworks => "networks", Arn("networkArn"), NETWORK_FIELDS, tokens: NEXT_LOWER,
        page_size: Some(100);
};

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
