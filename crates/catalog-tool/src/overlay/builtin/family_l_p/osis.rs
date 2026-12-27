use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        CreatePipeline, CreatePipelineEndpoint, DeletePipeline, DeletePipelineEndpoint,
        DeleteResourcePolicy, PutResourcePolicy, RevokePipelineEndpointConnections, StartPipeline,
        StopPipeline, TagResource, UntagResource, UpdatePipeline,
    ],
    deny(DenyReason::Content) => [GetPipeline, GetPipelineBlueprint],
    context("PipelineName") => [GetPipelineChangeProgress],
    context("ResourceArn") => [GetResourcePolicy],
    summary => [ListPipelineBlueprints, ListPipelineEndpointConnections],
    context("Arn") => [ListTagsForResource],
    context("PipelineConfigurationBody") => [ValidatePipeline],
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListPipelines", "Pipelines", Id::Arn("PipelineArn"), Next,
        &["PipelineArn", "Status", "PipelineName"], tags: "Tags"),
    inventory!(Region "ListPipelineEndpoints", "PipelineEndpoints", Id::Key(&["EndpointId"]), Next,
        &["EndpointId", "PipelineArn", "Status", "VpcId"]),
];

define_overlay!("osis", GROUPS, RESOURCES);
