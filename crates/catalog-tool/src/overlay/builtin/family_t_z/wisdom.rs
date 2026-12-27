use super::{Policy, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "wisdom",
        super::rows::compiled(super::wisdom_plans_1::ROWS)?,
        &[
            (
                "CreateAssistant CreateAssistantAssociation CreateContent CreateKnowledgeBase CreateQuickResponse CreateSession DeleteAssistant DeleteAssistantAssociation DeleteContent DeleteImportJob DeleteKnowledgeBase DeleteQuickResponse NotifyRecommendationsReceived RemoveKnowledgeBaseTemplateUri StartContentUpload StartImportJob TagResource UntagResource UpdateContent UpdateKnowledgeBaseTemplateUri UpdateQuickResponse",
                Policy::Mutating,
            ),
            (
                "GetContent GetContentSummary GetQuickResponse GetRecommendations GetSession ListContents ListQuickResponses QueryAssistant SearchContent SearchQuickResponses SearchSessions",
                Policy::Content,
            ),
            (
                "GetImportJob",
                Policy::Missing("importJobId, knowledgeBaseId"),
            ),
            ("ListImportJobs", Policy::Missing("knowledgeBaseId")),
            ("ListTagsForResource", Policy::TagOnly),
        ],
    )
}
