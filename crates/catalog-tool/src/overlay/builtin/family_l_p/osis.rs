use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreatePipeline,
            CreatePipelineEndpoint,
            DeletePipeline,
            DeletePipelineEndpoint,
            DeleteResourcePolicy,
            PutResourcePolicy,
            RevokePipelineEndpointConnections,
            StartPipeline,
            StopPipeline,
            TagResource,
            UntagResource,
            UpdatePipeline
        ],
        DenyReason::Mutating,
    ),
    Group::deny(ops![GetPipeline, GetPipelineBlueprint], DenyReason::Content),
    Group::context(ops![GetPipelineChangeProgress], "PipelineName"),
    Group::context(ops![GetResourcePolicy], "ResourceArn"),
    Group::summary(ops![
        ListPipelineBlueprints,
        ListPipelineEndpointConnections
    ]),
    Group::context(ops![ListTagsForResource], "Arn"),
    Group::context(ops![ValidatePipeline], "PipelineConfigurationBody"),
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

define_overlay!("osis", GROUPS, RESOURCES);
