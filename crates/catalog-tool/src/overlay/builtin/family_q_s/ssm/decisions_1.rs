use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetDefaultPatchBaseline",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members BaselineId, OperatingSystem. Pinned request/ownership contract: Retrieves the default patch baseline. Amazon Web Services Systems Manager supports creating multiple default patch baselines. For example, you can create a default patch baseline for each operating system. If you don't specify an operating system value, the default patch baseline for Windows is returned.",
        ),
        (
            "ListDocumentVersions",
            "Required Name needs a callable in-service parent; ListDocuments is not in the callable inventory, so no owned parent binding exists.",
        ),
        (
            "ListNodes",
            "Nodes carry Owner and Region and can span an organization. Current per-operation account/Region scope cannot route each node to its actual owner/Region.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "DisassociateOpsItemRelatedItem",
                "ModifyDocumentPermission",
                "PutComplianceItems",
                "PutInventory",
                "PutParameter",
                "PutResourcePolicy",
                "RegisterDefaultHostManagementConfiguration",
                "RegisterDefaultPatchBaseline",
                "RegisterPatchBaselineForPatchGroup",
                "RegisterTargetWithMaintenanceWindow",
                "RegisterTaskWithMaintenanceWindow",
            ],
        ),
        (DenyReason::Secret, &["GetAccessToken"]),
        (
            DenyReason::Content,
            &[
                "GetCommandInvocation",
                "GetDocument",
                "GetInventory",
                "GetInventorySchema",
                "GetOpsItem",
                "GetOpsSummary",
                "GetParameter",
                "GetParameterHistory",
                "GetParameters",
                "GetParametersByPath",
                "GetResourcePolicies",
                "ListCommandInvocations",
                "ListCommands",
                "ListComplianceItems",
                "ListOpsItemEvents",
            ],
        ),
    ],
};
