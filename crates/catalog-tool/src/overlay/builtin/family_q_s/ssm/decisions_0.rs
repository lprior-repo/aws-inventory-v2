use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeAssociation",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AssociationDescription. Pinned request/ownership contract: Describes the association for the specified target or managed node. If you created the association by using the Targets parameter, then you must retrieve the association by using the association ID.",
        ),
        (
            "DescribeAssociationExecutionTargets",
            "Required selectors AssociationId, ExecutionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AssociationExecutionTargets, NextToken. Pinned purpose: Views information about a specific execution of a specific association.",
        ),
        (
            "DescribeAssociationExecutions",
            "Required selectors AssociationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AssociationExecutions, NextToken. Pinned purpose: Views all executions for a specific association ID.",
        ),
        (
            "DescribeAutomationExecutions",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AutomationExecutionMetadataList, NextToken. Pinned request/ownership contract: Provides details about all active and terminated Automation executions.",
        ),
        (
            "DescribeAutomationStepExecutions",
            "Required selectors AutomationExecutionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members StepExecutions, NextToken. Pinned purpose: Information about all active and terminated step executions in an Automation workflow.",
        ),
        (
            "DescribeDocument",
            "Required selectors Name are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Document. Pinned purpose: Describes the specified Amazon Web Services Systems Manager document (SSM document).",
        ),
        (
            "DescribeDocumentPermission",
            "Required selectors Name, PermissionType are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members AccountIds, AccountSharingInfoList, NextToken. Pinned purpose: Describes the permissions for a Amazon Web Services Systems Manager document (SSM document). If you created the document, you are the owner. If a document is shared, it can either be shared privately (by specifying a user's Amazon Web Services accoun",
        ),
        (
            "DescribeEffectiveInstanceAssociations",
            "Required selectors InstanceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Associations, NextToken. Pinned purpose: All associations for the managed nodes.",
        ),
        (
            "DescribeEffectivePatchesForPatchBaseline",
            "Required selectors BaselineId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members EffectivePatches, NextToken. Pinned purpose: Retrieves the current effective patches (the patch and the approval state) for the specified patch baseline. Applies to patch baselines for Windows only.",
        ),
        (
            "DescribeInstanceAssociationsStatus",
            "Required selectors InstanceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members InstanceAssociationStatusInfos, NextToken. Pinned purpose: The status of the associations for the managed nodes.",
        ),
        (
            "DescribeInstancePatchStates",
            "Required selectors InstanceIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members InstancePatchStates, NextToken. Pinned purpose: Retrieves the high-level patch state of one or more managed nodes.",
        ),
        (
            "DescribeInstancePatchStatesForPatchGroup",
            "Required selectors PatchGroup are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members InstancePatchStates, NextToken. Pinned purpose: Retrieves the high-level patch state for the managed nodes in the specified patch group.",
        ),
        (
            "DescribeInstancePatches",
            "Required selectors InstanceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Patches, NextToken. Pinned purpose: Retrieves information about the patches on the specified managed node and their state relative to the patch baseline being used for the node.",
        ),
        (
            "DescribeInstanceProperties",
            "Instance properties duplicate managed-instance inventory with different optional identity alternatives. DescribeInstanceInformation provides a stable InstanceId root; properties require an explicit documented join.",
        ),
        (
            "DescribeMaintenanceWindowExecutionTaskInvocations",
            "Required selectors WindowExecutionId, TaskId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members WindowExecutionTaskInvocationIdentities, NextToken. Pinned purpose: Retrieves the individual task executions (one per target) for a particular task run as part of a maintenance window execution.",
        ),
        (
            "DescribeMaintenanceWindowExecutionTasks",
            "Required selectors WindowExecutionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members WindowExecutionTaskIdentities, NextToken. Pinned purpose: For a given maintenance window execution, lists the tasks that were run.",
        ),
        (
            "DescribeMaintenanceWindowExecutions",
            "Required selectors WindowId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members WindowExecutions, NextToken. Pinned purpose: Lists the executions of a maintenance window. This includes information about when the maintenance window was scheduled to be active, and information about tasks registered and run with the maintenance window.",
        ),
        (
            "DescribeMaintenanceWindowSchedule",
            "Returns projected future scheduled execution times; these are derived occurrences rather than stable configured resources. DescribeMaintenanceWindows is the root.",
        ),
        (
            "DescribeMaintenanceWindowTasks",
            "Required selectors WindowId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Tasks, NextToken. Pinned purpose: Lists the tasks in a maintenance window. For maintenance window tasks without a specified target, you can't supply values for --max-errors and --max-concurrency . Instead, the system inserts a placeholder value of 1 , which may be reported in the res",
        ),
        (
            "DescribeMaintenanceWindowsForTarget",
            "Required selectors Targets, ResourceType are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members WindowIdentities, NextToken. Pinned purpose: Retrieves information about the maintenance window targets or tasks that a managed node is associated with.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AddTagsToResource",
                "AssociateOpsItemRelatedItem",
                "CancelCommand",
                "CancelMaintenanceWindowExecution",
                "CreateAssociation",
                "CreateAssociationBatch",
                "CreateCloudConnector",
                "CreateDocument",
                "CreateMaintenanceWindow",
                "CreateOpsItem",
                "CreateOpsMetadata",
                "CreatePatchBaseline",
                "CreateResourceDataSync",
                "DeleteActivation",
                "DeleteAssociation",
                "DeleteCloudConnector",
                "DeleteDocument",
                "DeleteInventory",
                "DeleteMaintenanceWindow",
                "DeleteOpsItem",
                "DeleteOpsMetadata",
                "DeleteParameter",
                "DeleteParameters",
                "DeletePatchBaseline",
                "DeleteResourceDataSync",
                "DeleteResourcePolicy",
                "DeregisterDefaultHostManagementConfiguration",
                "DeregisterManagedInstance",
                "DeregisterPatchBaselineForPatchGroup",
                "DeregisterTargetFromMaintenanceWindow",
                "DeregisterTaskFromMaintenanceWindow",
            ],
        ),
        (DenyReason::Secret, &["CreateActivation"]),
        (DenyReason::ReferenceData, &["DescribeAvailablePatches"]),
        (DenyReason::Content, &["DescribeOpsItems"]),
    ],
};
