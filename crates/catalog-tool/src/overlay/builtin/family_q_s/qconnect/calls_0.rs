use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListAssistants",
        items: "assistantSummaries",
        identity: ResourceIdentity::Arn("assistantArn"),
        tags: Some("tags"),
        queryable: &["assistantId"],
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListKnowledgeBases",
        items: "knowledgeBaseSummaries",
        identity: ResourceIdentity::Arn("knowledgeBaseArn"),
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListAssistantAssociations",
        items: "assistantAssociationSummaries",
        identity: ResourceIdentity::Arn("assistantAssociationArn"),
        input: &[Input::Parent(
            "assistantId",
            "ListAssistants",
            "assistantId",
        )],
        tags: Some("tags"),
        queryable: &[
            "assistantArn",
            "associationData.knowledgeBaseAssociation.knowledgeBaseArn",
        ],
        ..Inventory::LOWER_NEXT_REGION
    },
];
