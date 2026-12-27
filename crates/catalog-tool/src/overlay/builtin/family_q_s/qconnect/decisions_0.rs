service_decisions! {
    defer {}
    deny {
        Mutating => [
            CreateAIAgent, CreateAIAgentVersion, CreateAIGuardrail, CreateAIGuardrailVersion,
            CreateAIPrompt, CreateAIPromptVersion, CreateAssistant, CreateAssistantAssociation,
            CreateContent, CreateContentAssociation, CreateKnowledgeBase, CreateMessageTemplate,
            CreateMessageTemplateAttachment, CreateMessageTemplateVersion, CreateQuickResponse,
            CreateSession, DeleteAIAgent, DeleteAIAgentVersion, DeleteAIGuardrail,
            DeleteAIGuardrailVersion, DeleteAIPrompt, DeleteAIPromptVersion, DeleteAssistant,
            DeleteAssistantAssociation, DeleteContent, DeleteContentAssociation, DeleteImportJob,
            DeleteKnowledgeBase, DeleteMessageTemplate, DeleteMessageTemplateAttachment,
            DeleteQuickResponse,
        ],
        Content => [GetContent, GetContentAssociation, GetContentSummary, GetMessageTemplate],
    }
}
