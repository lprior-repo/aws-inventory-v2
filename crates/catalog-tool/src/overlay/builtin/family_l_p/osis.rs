use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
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
        DenyReason::Mutating,
    ),
    Group::deny(
        &["GetPipeline", "GetPipelineBlueprint"],
        DenyReason::Content,
    ),
    Group::context(&["GetPipelineChangeProgress"], "PipelineName"),
    Group::context(&["GetResourcePolicy"], "ResourceArn"),
    Group::summary(&["ListPipelineBlueprints", "ListPipelineEndpointConnections"]),
    Group::context(&["ListTagsForResource"], "Arn"),
    Group::context(&["ValidatePipeline"], "PipelineConfigurationBody"),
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
