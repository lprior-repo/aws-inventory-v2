use super::support::{Review, arn, corr, inventory_rows, next};

service_policy! {
    "fis", inventory_rows! {
        "ListExperimentTemplates" => listed("experimentTemplates", arn(), next(),
            &["arn", "id"]).tags("tags"),
        "ListExperiments" => listed("experiments", arn(), next(),
            &["arn", "id", "experimentTemplateId"]).tags("tags"),
        "ListTargetAccountConfigurations" => bound("targetAccountConfigurations",
            corr(&["experimentTemplateId"], &["accountId"]), next(),
            &[("experimentTemplateId", "ListExperimentTemplates", "id")], &["accountId", "roleArn"]),
        "ListExperimentTargetAccountConfigurations" => bound("targetAccountConfigurations",
            corr(&["experimentId"], &["accountId"]), next(),
            &[("experimentId", "ListExperiments", "id")], &["accountId", "roleArn"]),
    }?;
    defer {
        ListActions => Review::Custom("AWS-managed FIS action catalog is reference data, not account-owned inventory.", "Lists the available FIS actions."),
        ListTargetResourceTypes => Review::Custom("AWS-managed FIS target-resource-type catalog is reference data, not account-owned inventory.", "Lists the target resource types."),
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    CreateExperimentTemplate, CreateTargetAccountConfiguration, DeleteExperimentTemplate,
    DeleteTargetAccountConfiguration, GetAction, GetExperiment,
    GetExperimentTargetAccountConfiguration, GetExperimentTemplate, GetSafetyLever,
    GetTargetAccountConfiguration, GetTargetResourceType, ListExperimentResolvedTargets,
    ListTagsForResource, StartExperiment, StopExperiment, TagResource, UntagResource,
    UpdateExperimentTemplate, UpdateSafetyLeverState, UpdateTargetAccountConfiguration,
}
