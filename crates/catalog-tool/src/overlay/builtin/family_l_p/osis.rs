use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "CreatePipeline",
            "CreatePipelineEndpoint",
            "DeletePipeline",
            "DeletePipelineEndpoint",
            "DeleteResourcePolicy",
            "PutResourcePolicy",
            "RevokePipelineEndpointConnections",
            "StartPipeline",
            "StopPipeline",
            "TagResource",
            "UntagResource",
            "UpdatePipeline",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &["GetPipeline", "GetPipelineBlueprint"],
        class: OverlayClass::Deny(DenyReason::Content),
        reason: None,
    },
    Group {
        operations: &["GetPipelineChangeProgress"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (PipelineName); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["GetResourcePolicy"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ListPipelineBlueprints", "ListPipelineEndpointConnections"],
        class: OverlayClass::Defer,
        reason: Some(
            "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
        ),
    },
    Group {
        operations: &["ListTagsForResource"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (Arn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
    Group {
        operations: &["ValidatePipeline"],
        class: OverlayClass::Defer,
        reason: Some(
            "Expansion requires request context (PipelineConfigurationBody); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
        ),
    },
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListPipelines",
        "Pipelines",
        Id::Arn("PipelineArn"),
        Some(("NextToken", "NextToken")),
        &["PipelineArn", "Status", "PipelineName"],
        Some("Tags"),
    ),
    Resource::regional_inventory(
        "ListPipelineEndpoints",
        "PipelineEndpoints",
        Id::Key(&["EndpointId"]),
        Some(("NextToken", "NextToken")),
        &["EndpointId", "PipelineArn", "Status", "VpcId"],
        None,
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("osis", GROUPS, RESOURCES)
}
