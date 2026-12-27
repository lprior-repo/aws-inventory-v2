use super::support::{corr, entries, kkey, op, reviewed_with_model_deferrals, tok};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "deadline",
        entries(&[
            op("ListFarms", "farms", kkey(&["farmId"]), tok("nextToken")).query(&[
                "farmId",
                "kmsKeyArn",
                "displayName",
            ]),
            op(
                "ListLicenseEndpoints",
                "licenseEndpoints",
                kkey(&["licenseEndpointId"]),
                tok("nextToken"),
            )
            .query(&["licenseEndpointId", "status", "statusMessage", "vpcId"]),
            op(
                "ListMonitors",
                "monitors",
                kkey(&["monitorId"]),
                tok("nextToken"),
            )
            .query(&["monitorId", "roleArn", "displayName"]),
            op(
                "ListFleets",
                "fleets",
                corr(&["farmId"], &["fleetId"]),
                tok("nextToken"),
            )
            .bind(&[("farmId", "ListFarms", "farmId")])
            .query(&[
                "farmId",
                "fleetId",
                "displayName",
                "status",
                "statusMessage",
                "autoScalingStatus",
            ]),
            op(
                "ListQueues",
                "queues",
                corr(&["farmId"], &["queueId"]),
                tok("nextToken"),
            )
            .bind(&[("farmId", "ListFarms", "farmId")])
            .query(&["farmId", "queueId", "displayName", "status"]),
            op(
                "ListLimits",
                "limits",
                corr(&["farmId"], &["limitId"]),
                tok("nextToken"),
            )
            .bind(&[("farmId", "ListFarms", "farmId")])
            .query(&["farmId", "limitId", "displayName", "amountRequirementName"]),
            op(
                "ListBudgets",
                "budgets",
                corr(&["farmId"], &["budgetId"]),
                tok("nextToken"),
            )
            .bind(&[("farmId", "ListFarms", "farmId")])
            .query(&["budgetId", "displayName", "status"]),
            op(
                "ListStorageProfiles",
                "storageProfiles",
                corr(&["farmId"], &["storageProfileId"]),
                tok("nextToken"),
            )
            .bind(&[("farmId", "ListFarms", "farmId")])
            .query(&["storageProfileId", "displayName", "osFamily"]),
            op(
                "ListQueueEnvironments",
                "environments",
                corr(&["farmId", "queueId"], &["queueEnvironmentId"]),
                tok("nextToken"),
            )
            .bind(&[("queueId", "ListQueues", "queueId")])
            .inherit(&[("farmId", "ListQueues", "farmId")])
            .query(&["queueEnvironmentId", "name", "priority"]),
            op(
                "ListQueueFleetAssociations",
                "queueFleetAssociations",
                corr(&["farmId"], &["queueId", "fleetId"]),
                tok("nextToken"),
            )
            .bind(&[("farmId", "ListFarms", "farmId")])
            .query(&["queueId", "fleetId", "status"]),
            op(
                "ListQueueLimitAssociations",
                "queueLimitAssociations",
                corr(&["farmId"], &["queueId", "limitId"]),
                tok("nextToken"),
            )
            .bind(&[("farmId", "ListFarms", "farmId")])
            .query(&["queueId", "limitId", "status"]),
            op(
                "ListVolumes",
                "volumes",
                corr(&["farmId", "fleetId"], &["volumeId"]),
                tok("nextToken"),
            )
            .bind(&[("fleetId", "ListFleets", "fleetId")])
            .inherit(&[("farmId", "ListFleets", "farmId")])
            .query(&[
                "farmId",
                "fleetId",
                "volumeId",
                "state",
                "availabilityZoneId",
                "attachedWorkerId",
            ]),
        ])?,
        &[super::s_deadline_decisions_2::ENTRIES],
        &[],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "AssociateMemberToFarm",
    "AssociateMemberToFleet",
    "AssociateMemberToJob",
    "AssociateMemberToQueue",
    "AssumeFleetRoleForRead",
    "AssumeFleetRoleForWorker",
    "AssumeQueueRoleForRead",
    "AssumeQueueRoleForUser",
    "AssumeQueueRoleForWorker",
    "BatchGetJob",
    "BatchGetJobEntity",
    "BatchGetSession",
    "BatchGetSessionAction",
    "BatchGetStep",
    "BatchGetTask",
    "BatchGetWorker",
    "BatchUpdateJob",
    "BatchUpdateTask",
    "CopyJobTemplate",
    "CreateBudget",
    "CreateFarm",
    "CreateFleet",
    "CreateJob",
    "CreateLicenseEndpoint",
    "CreateLimit",
    "CreateMonitor",
    "CreateQueue",
    "CreateQueueEnvironment",
    "CreateQueueFleetAssociation",
    "CreateQueueLimitAssociation",
    "CreateStorageProfile",
    "CreateWorker",
    "DeleteBudget",
    "DeleteFarm",
    "DeleteFleet",
    "DeleteLicenseEndpoint",
    "DeleteLimit",
    "DeleteMeteredProduct",
    "DeleteMonitor",
    "DeleteQueue",
    "DeleteQueueEnvironment",
    "DeleteQueueFleetAssociation",
    "DeleteQueueLimitAssociation",
    "DeleteStorageProfile",
    "DeleteVolume",
    "DeleteWorker",
    "DisassociateMemberFromFarm",
    "DisassociateMemberFromFleet",
    "DisassociateMemberFromJob",
    "DisassociateMemberFromQueue",
    "GetBudget",
    "GetFarm",
    "GetFleet",
    "GetJob",
    "GetLicenseEndpoint",
    "GetLimit",
    "GetMonitor",
    "GetMonitorSettings",
    "GetQueue",
    "GetQueueEnvironment",
    "GetQueueFleetAssociation",
    "GetQueueLimitAssociation",
    "GetSession",
    "GetSessionAction",
    "GetSessionsStatisticsAggregation",
    "GetStep",
    "GetStorageProfile",
    "GetStorageProfileForQueue",
    "GetTask",
    "GetVolume",
    "GetWorker",
    "ListFarmMembers",
    "ListFleetMembers",
    "ListJobMembers",
    "ListJobParameterDefinitions",
    "ListJobs",
    "ListMemberships",
    "ListMeteredProducts",
    "ListQueueMembers",
    "ListSessionActions",
    "ListSessions",
    "ListSessionsForWorker",
    "ListStepConsumers",
    "ListStepDependencies",
    "ListSteps",
    "ListStorageProfilesForQueue",
    "ListTagsForResource",
    "ListTasks",
    "PutMeteredProduct",
    "SearchJobs",
    "SearchSteps",
    "SearchTasks",
    "SearchWorkers",
    "StartSessionsStatisticsAggregation",
    "TagResource",
    "UntagResource",
    "UpdateBudget",
    "UpdateFarm",
    "UpdateFleet",
    "UpdateJob",
    "UpdateLimit",
    "UpdateMonitor",
    "UpdateMonitorSettings",
    "UpdateQueue",
    "UpdateQueueEnvironment",
    "UpdateQueueFleetAssociation",
    "UpdateQueueLimitAssociation",
    "UpdateSession",
    "UpdateStep",
    "UpdateStorageProfile",
    "UpdateTask",
    "UpdateWorker",
    "UpdateWorkerSchedule",
];
