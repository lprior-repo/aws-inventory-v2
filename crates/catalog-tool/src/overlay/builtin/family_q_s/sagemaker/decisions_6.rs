use super::super::construction::Decision;
use crate::classes::DenyReason;

pub(super) const DECISIONS: &[(&str, Decision)] = &[
    ("UpdateImage", Decision::Denied(DenyReason::Mutating)),
    ("UpdateImageVersion", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateInferenceComponent",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateInferenceComponentRuntimeConfig",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateInferenceExperiment",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateMlflowApp", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateMlflowTrackingServer",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateModelCard", Decision::Denied(DenyReason::Mutating)),
    ("UpdateModelPackage", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateMonitoringAlert",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateMonitoringSchedule",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateNotebookInstance",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateNotebookInstanceLifecycleConfig",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdatePartnerApp", Decision::Denied(DenyReason::Mutating)),
    ("UpdatePipeline", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdatePipelineExecution",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdatePipelineVersion",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateProject", Decision::Denied(DenyReason::Mutating)),
    ("UpdateSpace", Decision::Denied(DenyReason::Mutating)),
    ("UpdateTrainingJob", Decision::Denied(DenyReason::Mutating)),
    ("UpdateTrial", Decision::Denied(DenyReason::Mutating)),
    (
        "UpdateTrialComponent",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("UpdateUserProfile", Decision::Denied(DenyReason::Mutating)),
    ("UpdateWorkforce", Decision::Denied(DenyReason::Mutating)),
    ("UpdateWorkteam", Decision::Denied(DenyReason::Mutating)),
    (
        "DescribeCapacityReservation",
        Decision::Deferred(
            "Requires a capacity-reservation ARN not emitted by a reviewed SageMaker inventory enumeration.",
        ),
    ),
    (
        "DescribeGlobalInferenceGateway",
        Decision::Deferred(
            "Requires a gateway identifier not produced by a reviewed inventory binding.",
        ),
    ),
    (
        "DescribeInferenceRouter",
        Decision::Deferred(
            "Requires an inference-router name not produced by a reviewed inventory binding.",
        ),
    ),
    (
        "DescribeResourceAssociations",
        Decision::Deferred(
            "Requires a capacity-reservation ARN and returns association data without an approved complete resource identity.",
        ),
    ),
    (
        "GetCapacityReservationUsage",
        Decision::Deferred(
            "Returns usage data for a capacity reservation without a reviewed inventory-owned ARN binding.",
        ),
    ),
    (
        "GetEndpointPolicy",
        Decision::Deferred(
            "Requires a SageMaker endpoint identifier and returns policy content; no complete safe resource binding is reviewed.",
        ),
    ),
    (
        "ListCapacityReservations",
        Decision::Deferred(
            "No reviewed account or region scope and capacity-reservation enumeration contract is available.",
        ),
    ),
    (
        "ListGlobalInferenceGateways",
        Decision::Deferred(
            "No reviewed account/region-scoped global gateway enumeration and identity contract is available.",
        ),
    ),
    (
        "ListInferenceGateways",
        Decision::Deferred(
            "Requires an identifier selector not produced by a reviewed SageMaker inventory root.",
        ),
    ),
    (
        "ListInferenceRouters",
        Decision::Deferred(
            "No reviewed account/region-scoped inference-router enumeration and identity contract is available.",
        ),
    ),
    (
        "AddInferenceGateway",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "CreateGlobalInferenceGateway",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "CreateInferenceRouter",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeleteEndpointPolicy",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeleteGlobalInferenceGateway",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "DeleteInferenceRouter",
        Decision::Denied(DenyReason::Mutating),
    ),
    ("MoveClusterNodes", Decision::Denied(DenyReason::Mutating)),
    ("PutEndpointPolicy", Decision::Denied(DenyReason::Mutating)),
    (
        "RemoveInferenceGateway",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateGlobalInferenceGateway",
        Decision::Denied(DenyReason::Mutating),
    ),
    (
        "UpdateInferenceRouter",
        Decision::Denied(DenyReason::Mutating),
    ),
];
