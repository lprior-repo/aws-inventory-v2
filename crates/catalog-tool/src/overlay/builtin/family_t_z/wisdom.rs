use super::rows::{BindingSpec, NEXT_LOWER, Row};

const ROWS: &[Row] = plans! {
    GetAssistant => "assistant", Arn("assistantArn"), ASSISTANT_FIELDS, tags: Some("tags"),
        bindings: &[BindingSpec::same("assistantId", "ListAssistants")];
    GetAssistantAssociation => "assistantAssociation", Arn("assistantAssociationArn"),
        ASSISTANT_ASSOCIATION_FIELDS, tags: Some("tags"),
        bindings: &[BindingSpec::same("assistantAssociationId", "ListAssistantAssociations"), BindingSpec::same("assistantId", "ListAssistantAssociations")];
    GetKnowledgeBase => "knowledgeBase", Arn("knowledgeBaseArn"), KNOWLEDGE_BASE_FIELDS,
        tags: Some("tags"), bindings: &[BindingSpec::same("knowledgeBaseId", "ListKnowledgeBases")];
    ListAssistantAssociations => "assistantAssociationSummaries", Arn("assistantAssociationArn"),
        ASSISTANT_ASSOCIATION_FIELDS, tokens: NEXT_LOWER, page_size: Some(100), tags: Some("tags"),
        bindings: &[BindingSpec::same("assistantId", "ListAssistants")];
    ListAssistants => "assistantSummaries", Arn("assistantArn"), ASSISTANT_FIELDS, tokens: NEXT_LOWER,
        page_size: Some(100), tags: Some("tags");
    ListKnowledgeBases => "knowledgeBaseSummaries", Arn("knowledgeBaseArn"), KNOWLEDGE_BASE_FIELDS,
        tokens: NEXT_LOWER, page_size: Some(100), tags: Some("tags");
};

reviewed_service! {
    "wisdom", ROWS;
    Mutating => "CreateAssistant CreateAssistantAssociation CreateContent CreateKnowledgeBase CreateQuickResponse CreateSession DeleteAssistant DeleteAssistantAssociation DeleteContent DeleteImportJob DeleteKnowledgeBase DeleteQuickResponse NotifyRecommendationsReceived RemoveKnowledgeBaseTemplateUri StartContentUpload StartImportJob TagResource UntagResource UpdateContent UpdateKnowledgeBaseTemplateUri UpdateQuickResponse";
    Content => "GetContent GetContentSummary GetQuickResponse GetRecommendations GetSession ListContents ListQuickResponses QueryAssistant SearchContent SearchQuickResponses SearchSessions";
    Missing("importJobId, knowledgeBaseId") => "GetImportJob";
    Missing("knowledgeBaseId") => "ListImportJobs";
    TagOnly => "ListTagsForResource";
}

const ASSISTANT_FIELDS: &[&str] = &[
    "assistantId",
    "assistantArn",
    "name",
    "type",
    "status",
    "description",
];
const ASSISTANT_ASSOCIATION_FIELDS: &[&str] = &[
    "assistantAssociationId",
    "assistantAssociationArn",
    "assistantId",
    "assistantArn",
    "associationType",
    "associationData.knowledgeBaseAssociation.knowledgeBaseArn",
];
const KNOWLEDGE_BASE_FIELDS: &[&str] = &[
    "knowledgeBaseId",
    "knowledgeBaseArn",
    "name",
    "knowledgeBaseType",
    "status",
    "description",
];
