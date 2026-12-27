use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "GetNetwork",
        "$",
        "networkArn",
        None,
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
    .bind(&[BindingSpec::From("networkId", "ListNetworks", "networkId")]),
    Row::arn(
        "ListNetworks",
        "networks",
        "networkArn",
        Some(("nextToken", "nextToken")),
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
    .page(100),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
