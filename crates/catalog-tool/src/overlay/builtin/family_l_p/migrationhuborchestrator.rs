use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateTemplate",
            "CreateWorkflow",
            "CreateWorkflowStep",
            "CreateWorkflowStepGroup",
            "DeleteTemplate",
            "DeleteWorkflow",
            "DeleteWorkflowStep",
            "DeleteWorkflowStepGroup",
            "RetryWorkflowStep",
            "StartWorkflow",
            "StopWorkflow",
            "TagResource",
            "UntagResource",
            "UpdateTemplate",
            "UpdateWorkflow",
            "UpdateWorkflowStep",
            "UpdateWorkflowStepGroup",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetTemplate", "GetWorkflow"], "id"),
    Group::context(&["GetTemplateStep"], "id, templateId, stepGroupId"),
    Group::context(&["GetTemplateStepGroup"], "templateId, id"),
    Group::context(&["GetWorkflowStep"], "workflowId, stepGroupId, id"),
    Group::context(&["GetWorkflowStepGroup"], "id, workflowId"),
    Group::summary(&["ListPlugins", "ListTemplates"]),
    Group::context(&["ListTagsForResource"], "resourceArn"),
    Group::context(&["ListTemplateStepGroups"], "templateId"),
    Group::context(&["ListTemplateSteps"], "templateId, stepGroupId"),
    Group::context(&["ListWorkflowStepGroups"], "workflowId"),
    Group::context(&["ListWorkflowSteps"], "workflowId, stepGroupId"),
];

const RESOURCES: &[Resource] = &[Resource::home_region_inventory(
    "ListWorkflows",
    "migrationWorkflowSummary",
    Id::Key(&["id"]),
    Some(("nextToken", "nextToken")),
    &[
        "id",
        "name",
        "templateId",
        "adsApplicationConfigurationName",
        "status",
    ],
    None,
)];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("migrationhuborchestrator", GROUPS, RESOURCES)
}
