use super::rows::{NEXT_LOWER, Row};

pub(super) const ROWS: &[Row] = &[
    Row::get_arn(
        "GetNetwork",
        "$",
        "networkArn",
        &[
            "networkId",
            "networkName",
            "accessLevel",
            "awsAccountId",
            "networkArn",
            "standing",
            "freeTrialExpiration",
            "migrationState",
            "encryptionKeyArn",
        ],
    )
    .same("networkId", "ListNetworks"),
    Row::list_arn(
        "ListNetworks",
        "networks",
        "networkArn",
        NEXT_LOWER,
        100,
        &[
            "networkId",
            "networkName",
            "accessLevel",
            "awsAccountId",
            "networkArn",
            "standing",
            "freeTrialExpiration",
            "migrationState",
            "encryptionKeyArn",
        ],
    ),
];
