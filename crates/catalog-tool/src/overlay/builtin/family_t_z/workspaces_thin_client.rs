use super::rows::{BindingSpec, NEXT_LOWER, Row};

const ROWS: &[Row] = plans! {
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

reviewed_service! {
    "workspaces-thin-client", ROWS;
    Mutating => "CreateEnvironment DeleteDevice DeleteEnvironment DeregisterDevice TagResource UntagResource UpdateDevice UpdateEnvironment UpdateSoftwareSet";
    ReferenceData => "GetSoftwareSet ListSoftwareSets";
    TagOnly => "ListTagsForResource";
}

const ENVIRONMENT_FIELDS: &[&str] = &["id", "name", "desktopArn", "desktopType", "arn"];
