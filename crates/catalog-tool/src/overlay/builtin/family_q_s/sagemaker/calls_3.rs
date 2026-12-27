use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = inventory_calls! {
    Arn("ListHumanTaskUis", "HumanTaskUiSummaries", "HumanTaskUiArn"),
    Arn(
        "ListHyperParameterTuningJobs",
        "HyperParameterTuningJobSummaries",
        "HyperParameterTuningJobArn"
    ),
    Key("ListInferenceExperiments", "InferenceExperiments", &["Name"]),
    Arn("ListLabelingJobs", "LabelingJobSummaryList", "LabelingJobArn"),
    Arn(
        "ListModelBiasJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn"
    ),
    Arn("ListModelCards", "ModelCardSummaries", "ModelCardArn"),
    Arn(
        "ListModelExplainabilityJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn"
    ),
    Arn("ListModelPackages", "ModelPackageSummaryList", "ModelPackageArn")
        .query(&["ModelPackageGroupName"]),
    Arn(
        "ListModelQualityJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn"
    ),
    Arn(
        "ListMonitoringSchedules",
        "MonitoringScheduleSummaries",
        "MonitoringScheduleArn"
    ),
    Correlated(
        "ListModelCardVersions",
        "ModelCardVersionSummaryList",
        "ModelCardName",
        &["ModelCardVersion"]
    )
    .input(&[Input::Parent("ModelCardName", "ListModelCards", "ModelCardName")]),
};
