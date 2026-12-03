use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListOpsItemRelatedItems",
            "Required selector OpsItemId is not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling. Pinned purpose: Lists related items for an OpsItem.",
        ),
        (
            "DescribeAssociation",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AssociationDescription. Pinned request/ownership contract: Describes the association for the specified target or managed node. If you created the association by using the Targets parameter, then you must retrieve the association by using the association ID.",
        ),
        (
            "DescribeAutomationExecutions",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members AutomationExecutionMetadataList, NextToken. Pinned request/ownership contract: Provides details about all active and terminated Automation executions.",
        ),
        (
            "DescribeInstanceProperties",
            "Instance properties duplicate managed-instance inventory with different optional identity alternatives. DescribeInstanceInformation provides a stable InstanceId root; properties require an explicit documented join.",
        ),
        (
            "DescribeMaintenanceWindowSchedule",
            "Returns projected future scheduled execution times; these are derived occurrences rather than stable configured resources. DescribeMaintenanceWindows is the root.",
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
