use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ValidateCloudConnector",
        "Required selectors CloudConnectorId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ValidationFindings, NextToken. Pinned purpose: Validates the configuration and connectivity of a cloud connector.",
    )],
    denied: &[(
        DenyReason::Mutating,
        &[
            "RemoveTagsFromResource",
            "ResetServiceSetting",
            "ResumeSession",
            "SendAutomationSignal",
            "SendCommand",
            "StartAccessRequest",
            "StartAssociationsOnce",
            "StartAutomationExecution",
            "StartChangeRequestExecution",
            "StartExecutionPreview",
            "StartSession",
            "StopAutomationExecution",
            "TerminateSession",
            "UnlabelParameterVersion",
            "UpdateAssociation",
            "UpdateAssociationStatus",
            "UpdateCloudConnector",
            "UpdateDocument",
            "UpdateDocumentDefaultVersion",
            "UpdateDocumentMetadata",
            "UpdateMaintenanceWindow",
            "UpdateMaintenanceWindowTarget",
            "UpdateMaintenanceWindowTask",
            "UpdateManagedInstanceRole",
            "UpdateOpsItem",
            "UpdateOpsMetadata",
            "UpdatePatchBaseline",
            "UpdateResourceDataSync",
            "UpdateServiceSetting",
        ],
    )],
};
