use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CancelBatchJobExecution,
            CreateApplication,
            CreateDataSetExportTask,
            CreateDataSetImportTask,
            CreateDeployment,
            CreateEnvironment,
            DeleteApplication,
            DeleteApplicationFromEnvironment,
            DeleteEnvironment,
            StartApplication,
            StartBatchJob,
            StopApplication,
            TagResource,
            UntagResource,
            UpdateApplication,
            UpdateEnvironment
        ],
        DenyReason::Mutating,
    ),
    Group::deny(
        ops![GetApplication, GetApplicationVersion, GetDataSetDetails],
        DenyReason::Content,
    ),
    Group::context(
        ops![GetBatchJobExecution, ListBatchJobRestartPoints],
        "applicationId, executionId",
    ),
    Group::context(
        ops![GetDataSetExportTask, GetDataSetImportTask],
        "applicationId, taskId",
    ),
    Group::context(ops![GetDeployment], "deploymentId, applicationId"),
    Group::summary(ops![GetSignedBluinsightsUrl, ListEngineVersions]),
    Group::context(
        ops![
            ListApplicationVersions,
            ListBatchJobDefinitions,
            ListBatchJobExecutions,
            ListDataSetExportHistory,
            ListDataSetImportHistory,
            ListDataSets,
            ListDeployments
        ],
        "applicationId",
    ),
    Group::context(ops![ListTagsForResource], "resourceArn"),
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

define_overlay!("m2", GROUPS, RESOURCES);
