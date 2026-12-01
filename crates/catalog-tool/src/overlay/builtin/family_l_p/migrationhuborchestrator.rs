use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &["GetTemplate", "GetWorkflow"],
        "Expansion requires request context (id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetTemplateStep"],
        "Expansion requires request context (id, templateId, stepGroupId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetTemplateStepGroup"],
        "Expansion requires request context (templateId, id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetWorkflowStep"],
        "Expansion requires request context (workflowId, stepGroupId, id); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetWorkflowStepGroup"],
        "Expansion requires request context (id, workflowId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListPlugins", "ListTemplates"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListTagsForResource"],
        "Expansion requires request context (resourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTemplateStepGroups"],
        "Expansion requires request context (templateId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListTemplateSteps"],
        "Expansion requires request context (templateId, stepGroupId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListWorkflowStepGroups"],
        "Expansion requires request context (workflowId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListWorkflowSteps"],
        "Expansion requires request context (workflowId, stepGroupId); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[Resource {
    operation: "ListWorkflows",
    items: "migrationWorkflowSummary",
    id: Id::Key(&["id"]),
    scope: Scope::HomeRegion,
    tokens: Some(("nextToken", "nextToken")),
    query: &[
        "id",
        "name",
        "templateId",
        "adsApplicationConfigurationName",
        "status",
    ],
    tags: None,
    bindings: &[],
    fixed: &[],
}];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("migrationhuborchestrator", GROUPS, RESOURCES)
}
