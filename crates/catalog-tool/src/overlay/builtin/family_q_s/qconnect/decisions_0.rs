use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateAIAgent",
                "CreateAIAgentVersion",
                "CreateAIGuardrail",
                "CreateAIGuardrailVersion",
                "CreateAIPrompt",
                "CreateAIPromptVersion",
                "CreateAssistant",
                "CreateAssistantAssociation",
                "CreateContent",
                "CreateContentAssociation",
                "CreateKnowledgeBase",
                "CreateMessageTemplate",
                "CreateMessageTemplateAttachment",
                "CreateMessageTemplateVersion",
                "CreateQuickResponse",
                "CreateSession",
                "DeleteAIAgent",
                "DeleteAIAgentVersion",
                "DeleteAIGuardrail",
                "DeleteAIGuardrailVersion",
                "DeleteAIPrompt",
                "DeleteAIPromptVersion",
                "DeleteAssistant",
                "DeleteAssistantAssociation",
                "DeleteContent",
                "DeleteContentAssociation",
                "DeleteImportJob",
                "DeleteKnowledgeBase",
                "DeleteMessageTemplate",
                "DeleteMessageTemplateAttachment",
                "DeleteQuickResponse",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "GetContent",
                "GetContentAssociation",
                "GetContentSummary",
                "GetMessageTemplate",
            ],
        ),
    ],
};
