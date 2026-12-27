use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateTemplate,
            CreateWorkflow,
            CreateWorkflowStep,
            CreateWorkflowStepGroup,
            DeleteTemplate,
            DeleteWorkflow,
            DeleteWorkflowStep,
            DeleteWorkflowStepGroup,
            RetryWorkflowStep,
            StartWorkflow,
            StopWorkflow,
            TagResource,
            UntagResource,
            UpdateTemplate,
            UpdateWorkflow,
            UpdateWorkflowStep,
            UpdateWorkflowStepGroup
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetTemplate, GetWorkflow], "id"),
    Group::context(ops![GetTemplateStep], "id, templateId, stepGroupId"),
    Group::context(ops![GetTemplateStepGroup], "templateId, id"),
    Group::context(ops![GetWorkflowStep], "workflowId, stepGroupId, id"),
    Group::context(ops![GetWorkflowStepGroup], "id, workflowId"),
    Group::summary(ops![ListPlugins, ListTemplates]),
    Group::context(ops![ListTagsForResource], "resourceArn"),
    Group::context(ops![ListTemplateStepGroups], "templateId"),
    Group::context(ops![ListTemplateSteps], "templateId, stepGroupId"),
    Group::context(ops![ListWorkflowStepGroups], "workflowId"),
    Group::context(ops![ListWorkflowSteps], "workflowId, stepGroupId"),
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

define_overlay!("migrationhuborchestrator", GROUPS, RESOURCES);
