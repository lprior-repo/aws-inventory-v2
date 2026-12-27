use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListHumanTaskUis",
        items: "HumanTaskUiSummaries",
        identity: ResourceIdentity::Arn("HumanTaskUiArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListHyperParameterTuningJobs",
        items: "HyperParameterTuningJobSummaries",
        identity: ResourceIdentity::Arn("HyperParameterTuningJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListInferenceExperiments",
        items: "InferenceExperiments",
        identity: ResourceIdentity::Key(&["Name"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListLabelingJobs",
        items: "LabelingJobSummaryList",
        identity: ResourceIdentity::Arn("LabelingJobArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModelBiasJobDefinitions",
        items: "JobDefinitionSummaries",
        identity: ResourceIdentity::Arn("MonitoringJobDefinitionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModelCards",
        items: "ModelCardSummaries",
        identity: ResourceIdentity::Arn("ModelCardArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModelExplainabilityJobDefinitions",
        items: "JobDefinitionSummaries",
        identity: ResourceIdentity::Arn("MonitoringJobDefinitionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModelPackages",
        items: "ModelPackageSummaryList",
        identity: ResourceIdentity::Arn("ModelPackageArn"),
        queryable: &["ModelPackageGroupName"],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModelQualityJobDefinitions",
        items: "JobDefinitionSummaries",
        identity: ResourceIdentity::Arn("MonitoringJobDefinitionArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListMonitoringSchedules",
        items: "MonitoringScheduleSummaries",
        identity: ResourceIdentity::Arn("MonitoringScheduleArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListModelCardVersions",
        items: "ModelCardVersionSummaryList",
        identity: ResourceIdentity::Correlated("ModelCardName", &["ModelCardVersion"]),
        input: &[Input::Parent(
            "ModelCardName",
            "ListModelCards",
            "ModelCardName",
        )],
        ..Inventory::NEXT_REGION
    },
];
