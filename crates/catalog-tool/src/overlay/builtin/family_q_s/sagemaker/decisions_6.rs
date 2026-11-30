use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[(
        DenyReason::Mutating,
        &[
            "UpdateImage",
            "UpdateImageVersion",
            "UpdateInferenceComponent",
            "UpdateInferenceComponentRuntimeConfig",
            "UpdateInferenceExperiment",
            "UpdateMlflowApp",
            "UpdateMlflowTrackingServer",
            "UpdateModelCard",
            "UpdateModelPackage",
            "UpdateMonitoringAlert",
            "UpdateMonitoringSchedule",
            "UpdateNotebookInstance",
            "UpdateNotebookInstanceLifecycleConfig",
            "UpdatePartnerApp",
            "UpdatePipeline",
            "UpdatePipelineExecution",
            "UpdatePipelineVersion",
            "UpdateProject",
            "UpdateSpace",
            "UpdateTrainingJob",
            "UpdateTrial",
            "UpdateTrialComponent",
            "UpdateUserProfile",
            "UpdateWorkforce",
            "UpdateWorkteam",
        ],
    )],
};
