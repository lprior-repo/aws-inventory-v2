use super::super::construction::{Input, Inventory, arn, correlated, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListHumanTaskUis", "HumanTaskUiSummaries", "HumanTaskUiArn"),
    arn(
        "ListHyperParameterTuningJobs",
        "HyperParameterTuningJobSummaries",
        "HyperParameterTuningJobArn",
    ),
    key(
        "ListInferenceExperiments",
        "InferenceExperiments",
        &["Name"],
    ),
    arn(
        "ListLabelingJobs",
        "LabelingJobSummaryList",
        "LabelingJobArn",
    ),
    arn(
        "ListModelBiasJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn",
    ),
    arn("ListModelCards", "ModelCardSummaries", "ModelCardArn"),
    arn(
        "ListModelExplainabilityJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn",
    ),
    arn(
        "ListModelPackages",
        "ModelPackageSummaryList",
        "ModelPackageArn",
    )
    .query(&["ModelPackageGroupName"]),
    arn(
        "ListModelQualityJobDefinitions",
        "JobDefinitionSummaries",
        "MonitoringJobDefinitionArn",
    ),
    arn(
        "ListMonitoringSchedules",
        "MonitoringScheduleSummaries",
        "MonitoringScheduleArn",
    ),
    correlated(
        "ListModelCardVersions",
        "ModelCardVersionSummaryList",
        "ModelCardName",
        &["ModelCardVersion"],
    )
    .input(&[Input::Parent(
        "ModelCardName",
        "ListModelCards",
        "ModelCardName",
    )]),
];
