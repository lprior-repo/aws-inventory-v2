use super::super::construction::{Input, Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListAssistants", "assistantSummaries", "assistantArn")
        .lower()
        .tags("tags")
        .query(&["assistantId"]),
    arn(
        "ListKnowledgeBases",
        "knowledgeBaseSummaries",
        "knowledgeBaseArn",
    )
    .lower()
    .tags("tags"),
    arn(
        "ListAssistantAssociations",
        "assistantAssociationSummaries",
        "assistantAssociationArn",
    )
    .lower()
    .input(&[Input::Parent(
        "assistantId",
        "ListAssistants",
        "assistantId",
    )])
    .tags("tags")
    .query(&[
        "assistantArn",
        "associationData.knowledgeBaseAssociation.knowledgeBaseArn",
    ]),
];
