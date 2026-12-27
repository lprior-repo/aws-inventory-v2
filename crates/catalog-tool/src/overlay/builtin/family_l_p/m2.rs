use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CancelBatchJobExecution",
            "CreateApplication",
            "CreateDataSetExportTask",
            "CreateDataSetImportTask",
            "CreateDeployment",
            "CreateEnvironment",
            "DeleteApplication",
            "DeleteApplicationFromEnvironment",
            "DeleteEnvironment",
            "StartApplication",
            "StartBatchJob",
            "StopApplication",
            "TagResource",
            "UntagResource",
            "UpdateApplication",
            "UpdateEnvironment",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        &[
            "GetApplication",
            "GetApplicationVersion",
            "GetDataSetDetails",
        ],
        DenyReason::Content,
    ),
    Group::context(
        &["GetBatchJobExecution", "ListBatchJobRestartPoints"],
        "applicationId, executionId",
    ),
    Group::context(
        &["GetDataSetExportTask", "GetDataSetImportTask"],
        "applicationId, taskId",
    ),
    Group::context(&["GetDeployment"], "deploymentId, applicationId"),
    Group::summary(&["GetSignedBluinsightsUrl", "ListEngineVersions"]),
    Group::context(
        &[
            "ListApplicationVersions",
            "ListBatchJobDefinitions",
            "ListBatchJobExecutions",
            "ListDataSetExportHistory",
            "ListDataSetImportHistory",
            "ListDataSets",
            "ListDeployments",
        ],
        "applicationId",
    ),
    Group::context(&["ListTagsForResource"], "resourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListApplications",
        "applications",
        Id::Arn("applicationArn"),
        Some(("nextToken", "nextToken")),
        &[
            "applicationArn",
            "name",
            "applicationId",
            "status",
            "engineType",
            "environmentId",
            "versionStatus",
            "deploymentStatus",
            "roleArn",
        ],
        None,
    ),
    Resource::regional_inventory(
        "ListEnvironments",
        "environments",
        Id::Arn("environmentArn"),
        Some(("nextToken", "nextToken")),
        &[
            "environmentArn",
            "name",
            "environmentId",
            "instanceType",
            "status",
            "engineType",
            "networkType",
        ],
        None,
    ),
    Resource {
        bindings: &[("environmentId", "ListEnvironments", "environmentId")],
        ..Resource::regional_inventory(
            "GetEnvironment",
            "$",
            Id::Arn("environmentArn"),
            None,
            &[
                "environmentArn",
                "name",
                "environmentId",
                "instanceType",
                "status",
                "engineType",
                "vpcId",
                "loadBalancerArn",
                "kmsKeyId",
                "networkType",
            ],
            Some("tags"),
        )
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("m2", GROUPS, RESOURCES)
}
