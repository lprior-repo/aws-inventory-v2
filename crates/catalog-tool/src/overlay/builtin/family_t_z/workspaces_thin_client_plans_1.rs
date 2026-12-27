use super::rows::{BindingSpec, Row};
use crate::overlay::{NameError, OperationOverlay};

const ROWS: &[Row] = &[
    Row::arn(
        "GetDevice",
        "device",
        "arn",
        None,
        &[
            "id",
            "serialNumber",
            "name",
            "model",
            "environmentId",
            "status",
            "currentSoftwareSetId",
            "currentSoftwareSetVersion",
            "desiredSoftwareSetId",
            "pendingSoftwareSetId",
            "pendingSoftwareSetVersion",
            "softwareSetUpdateSchedule",
            "softwareSetComplianceStatus",
            "softwareSetUpdateStatus",
            "arn",
            "kmsKeyArn",
            "lastUserId",
        ],
    )
    .bind(&[BindingSpec::From("id", "ListDevices", "id")]),
    Row::arn(
        "GetEnvironment",
        "environment",
        "arn",
        None,
        &["id", "name", "desktopArn", "desktopType", "arn"],
    )
    .bind(&[BindingSpec::From("id", "ListEnvironments", "id")])
    .exclude(&["environment.activationCode"]),
    Row::arn(
        "ListDevices",
        "devices",
        "arn",
        Some(("nextToken", "nextToken")),
        &[
            "id",
            "serialNumber",
            "name",
            "model",
            "environmentId",
            "status",
            "currentSoftwareSetId",
            "desiredSoftwareSetId",
            "pendingSoftwareSetId",
            "softwareSetUpdateSchedule",
            "arn",
            "lastUserId",
        ],
    )
    .page(50),
    Row::arn(
        "ListEnvironments",
        "environments",
        "arn",
        Some(("nextToken", "nextToken")),
        &["id", "name", "desktopArn", "desktopType", "arn"],
    )
    .page(50)
    .exclude(&["environments.activationCode"]),
];

pub(super) fn plans() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    super::rows::compiled(ROWS)
}
