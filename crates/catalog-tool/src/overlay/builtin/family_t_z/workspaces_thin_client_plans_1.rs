use super::rows::{NEXT_LOWER, Row};

pub(super) const ROWS: &[Row] = &[
    Row::get_arn(
        "GetDevice",
        "device",
        "arn",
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
    .same("id", "ListDevices"),
    Row::get_arn(
        "GetEnvironment",
        "environment",
        "arn",
        &["id", "name", "desktopArn", "desktopType", "arn"],
    )
    .same("id", "ListEnvironments")
    .exclude(&["environment.activationCode"]),
    Row::list_arn(
        "ListDevices",
        "devices",
        "arn",
        NEXT_LOWER,
        50,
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
    ),
    Row::list_arn(
        "ListEnvironments",
        "environments",
        "arn",
        NEXT_LOWER,
        50,
        &["id", "name", "desktopArn", "desktopType", "arn"],
    )
    .exclude(&["environments.activationCode"]),
];
