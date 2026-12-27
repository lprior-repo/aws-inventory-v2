use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CancelBatchJobExecution, CreateApplication, CreateDataSetExportTask,
        CreateDataSetImportTask, CreateDeployment, CreateEnvironment, DeleteApplication,
        DeleteApplicationFromEnvironment, DeleteEnvironment, StartApplication, StartBatchJob,
        StopApplication, TagResource, UntagResource, UpdateApplication, UpdateEnvironment,
    ],
    deny(DenyReason::Content) => [GetApplication, GetApplicationVersion, GetDataSetDetails],
    context("applicationId, executionId") => [GetBatchJobExecution, ListBatchJobRestartPoints],
    context("applicationId, taskId") => [GetDataSetExportTask, GetDataSetImportTask],
    context("deploymentId, applicationId") => [GetDeployment],
    summary => [GetSignedBluinsightsUrl, ListEngineVersions],
    context("applicationId") => [
        ListApplicationVersions, ListBatchJobDefinitions, ListBatchJobExecutions,
        ListDataSetExportHistory, ListDataSetImportHistory, ListDataSets, ListDeployments,
    ],
    context("resourceArn") => [ListTagsForResource],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListApplications", "applications", Id::Arn("applicationArn"), LowerNext,
    &[
        "applicationArn", "name", "applicationId", "status", "engineType", "environmentId",
        "versionStatus", "deploymentStatus", "roleArn",
    ]),
    inventory!(Region "ListEnvironments", "environments", Id::Arn("environmentArn"), LowerNext,
        &["environmentArn", "name", "environmentId", "instanceType", "status", "engineType", "networkType"]),
    Resource {
        bindings: &[("environmentId", "ListEnvironments", "environmentId")],
        ..inventory!(Region "GetEnvironment", "$", Id::Arn("environmentArn"), None,
            &[
                "environmentArn", "name", "environmentId", "instanceType", "status", "engineType",
                "vpcId", "loadBalancerArn", "kmsKeyId", "networkType",
            ], tags: "tags")
    },
];

define_overlay!("m2", GROUPS, RESOURCES);
