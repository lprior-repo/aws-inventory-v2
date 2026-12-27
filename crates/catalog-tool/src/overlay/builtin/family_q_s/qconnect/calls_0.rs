use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListAssistants",
        "assistantSummaries",
        "assistantArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .tags("tags")
    .query(&["assistantId"]),
    Inventory::arn(
        "ListKnowledgeBases",
        "knowledgeBaseSummaries",
        "knowledgeBaseArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .tags("tags"),
    Inventory::arn(
        "ListAssistantAssociations",
        "assistantAssociationSummaries",
        "assistantAssociationArn",
        Inventory::LOWER_NEXT_REGION,
    )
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
