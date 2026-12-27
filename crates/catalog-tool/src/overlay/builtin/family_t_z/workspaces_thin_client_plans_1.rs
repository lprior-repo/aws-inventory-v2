use super::rows::{BindingSpec, NEXT_LOWER, Row};

pub(super) const ROWS: &[Row] = plans! {
    GetDevice => "device", Arn("arn"),
        &[
            "id", "serialNumber", "name", "model", "environmentId", "status", "currentSoftwareSetId",
            "currentSoftwareSetVersion", "desiredSoftwareSetId", "pendingSoftwareSetId",
            "pendingSoftwareSetVersion", "softwareSetUpdateSchedule", "softwareSetComplianceStatus",
            "softwareSetUpdateStatus", "arn", "kmsKeyArn", "lastUserId",
        ], bindings: &[BindingSpec::same("id", "ListDevices")];
    GetEnvironment => "environment", Arn("arn"), ENVIRONMENT_FIELDS,
        bindings: &[BindingSpec::same("id", "ListEnvironments")],
        excluded: &["environment.activationCode"];
    ListDevices => "devices", Arn("arn"),
        &[
            "id", "serialNumber", "name", "model", "environmentId", "status", "currentSoftwareSetId",
            "desiredSoftwareSetId", "pendingSoftwareSetId", "softwareSetUpdateSchedule", "arn",
            "lastUserId",
        ], tokens: NEXT_LOWER, page_size: Some(50);
    ListEnvironments => "environments", Arn("arn"), ENVIRONMENT_FIELDS, tokens: NEXT_LOWER,
        page_size: Some(50), excluded: &["environments.activationCode"];
};

const ENVIRONMENT_FIELDS: &[&str] = &["id", "name", "desktopArn", "desktopType", "arn"];
