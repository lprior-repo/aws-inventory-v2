use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListDeviceFleets",
            "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its device fleet listing is retired, so the operation remains noncallable.",
        ),
        (
            "ListDevices",
            "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its device listing is retired, so the operation remains noncallable.",
        ),
        (
            "ListEdgeDeploymentPlans",
            "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its deployment plan listing is retired, so the operation remains noncallable.",
        ),
        (
            "ListEdgePackagingJobs",
            "Amazon SageMaker Edge Manager reached end of life on April 26, 2024; its packaging job listing is retired, so the operation remains noncallable.",
        ),
        (
            "DescribeCapacityReservation",
            "Requires a capacity-reservation ARN not emitted by a reviewed SageMaker inventory enumeration.",
        ),
        (
            "DescribeGlobalInferenceGateway",
            "Requires a gateway identifier not produced by a reviewed inventory binding.",
        ),
        (
            "DescribeInferenceRouter",
            "Requires an inference-router name not produced by a reviewed inventory binding.",
        ),
        (
            "DescribeResourceAssociations",
            "Requires a capacity-reservation ARN and returns association data without an approved complete resource identity.",
        ),
        (
            "GetCapacityReservationUsage",
            "Returns usage data for a capacity reservation without a reviewed inventory-owned ARN binding.",
        ),
        (
            "GetEndpointPolicy",
            "Requires a SageMaker endpoint identifier and returns policy content; no complete safe resource binding is reviewed.",
        ),
    ],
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
            "AddInferenceGateway",
            "CreateGlobalInferenceGateway",
            "CreateInferenceRouter",
            "DeleteEndpointPolicy",
            "DeleteGlobalInferenceGateway",
            "DeleteInferenceRouter",
            "MoveClusterNodes",
            "PutEndpointPolicy",
            "RemoveInferenceGateway",
            "UpdateGlobalInferenceGateway",
            "UpdateInferenceRouter",
        ],
    )],
};
