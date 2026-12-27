use super::policy;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    let approved = vec![
        policy::regional_arn_query(
            "SearchFlowTemplates",
            "summaries",
            "arn",
            policy::NEXT_LOWER,
        )?,
        policy::regional_arn_query(
            "SearchSystemTemplates",
            "summaries",
            "arn",
            policy::NEXT_LOWER,
        )?,
        policy::regional_arn_query(
            "SearchSystemInstances",
            "summaries",
            "arn",
            policy::NEXT_LOWER,
        )?,
    ];
    policy::finish(
        "iotthingsgraph",
        approved,
        DEFERRED,
        "Search summaries for flow/system templates and system instances are metadata, unlike their definition/document detail calls, which are denied. Namespaces and execution/dependent searches remain unapproved.",
        &[
            (policy::DenyReason::Mutating, MUTATING),
            (policy::DenyReason::Content, CONTENT),
        ],
    )
}

const DEFERRED: &[&str] = ops![
    DescribeNamespace GetFlowTemplateRevisions GetNamespaceDeletionStatus GetSystemTemplateRevisions GetUploadStatus ListTagsForResource
    SearchEntities SearchFlowExecutions SearchThings
];

const MUTATING: &[&str] = ops![
    AssociateEntityToThing CreateFlowTemplate CreateSystemInstance CreateSystemTemplate DeleteFlowTemplate DeleteNamespace
    DeleteSystemInstance DeleteSystemTemplate DeploySystemInstance DeprecateFlowTemplate DeprecateSystemTemplate DissociateEntityFromThing
    TagResource UndeploySystemInstance UntagResource UpdateFlowTemplate UpdateSystemTemplate UploadEntityDefinitions
];

const CONTENT: &[&str] = ops![
    GetEntities GetFlowTemplate GetSystemInstance GetSystemTemplate ListFlowExecutionMessages
];
