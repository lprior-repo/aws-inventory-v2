use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ActivateMessageTemplate",
            "Required selectors knowledgeBaseId, messageTemplateId, versionNumber are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members messageTemplateArn, messageTemplateId, versionNumber. Pinned purpose: Activates a specific version of the Amazon Q in Connect message template. After the version is activated, the previous active version will be deactivated automatically. You can use the $ACTIVE_VERSION qualifier later to reference the version that is ",
        ),
        (
            "DeactivateMessageTemplate",
            "Required selectors knowledgeBaseId, messageTemplateId, versionNumber are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members messageTemplateArn, messageTemplateId, versionNumber. Pinned purpose: Deactivates a specific version of the Amazon Q in Connect message template . After the version is deactivated, you can no longer use the $ACTIVE_VERSION qualifier to reference the version in active status.",
        ),
        (
            "GetAIAgent",
            "Required selectors assistantId, aiAgentId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members aiAgent, versionNumber. Pinned purpose: Gets an Amazon Q in Connect AI Agent.",
        ),
        (
            "GetAIGuardrail",
            "Required selectors assistantId, aiGuardrailId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members aiGuardrail, versionNumber. Pinned purpose: Gets the Amazon Q in Connect AI Guardrail.",
        ),
        (
            "GetAIPrompt",
            "Required selectors assistantId, aiPromptId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members aiPrompt, versionNumber. Pinned purpose: Gets and Amazon Q in Connect AI Prompt.",
        ),
        (
            "GetAssistant",
            "Required selectors assistantId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members assistant. Pinned purpose: Retrieves information about an assistant.",
        ),
        (
            "GetAssistantAssociation",
            "Required selectors assistantAssociationId, assistantId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members assistantAssociation. Pinned purpose: Retrieves information about an assistant association.",
        ),
        (
            "GetImportJob",
            "Required selectors importJobId, knowledgeBaseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members importJob. Pinned purpose: Retrieves the started import job.",
        ),
        (
            "GetKnowledgeBase",
            "Required selectors knowledgeBaseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members knowledgeBase. Pinned purpose: Retrieves information about the knowledge base.",
        ),
        (
            "GetNextMessage",
            "Required selectors assistantId, sessionId, nextMessageToken are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members type, response, requestMessageId, conversationState, nextMessageToken, conversationSessionData, chunkedResponseTerminated. Pinned purpose: Retrieves next message on an Amazon Q in Connect session.",
        ),
        (
            "GetQuickResponse",
            "Required selectors quickResponseId, knowledgeBaseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members quickResponse. Pinned purpose: Retrieves the quick response.",
        ),
        (
            "GetRecommendations",
            "Required selectors assistantId, sessionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members recommendations, triggers. Pinned purpose: This API will be discontinued starting June 1, 2024. To receive generative responses after March 1, 2024, you will need to create a new Assistant in the Connect Customer console and integrate the Amazon Q in Connect JavaScript library (amazon-q-conne",
        ),
        (
            "GetSession",
            "Required selectors assistantId, sessionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members session. Pinned purpose: Retrieves information for a specified session.",
        ),
        (
            "ListAIAgentVersions",
            "Required selectors assistantId, aiAgentId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members aiAgentVersionSummaries, nextToken. Pinned purpose: List AI Agent versions.",
        ),
        (
            "ListAIAgents",
            "Required selectors assistantId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members aiAgentSummaries, nextToken. Pinned purpose: Lists AI Agents.",
        ),
        (
            "ListAIGuardrailVersions",
            "Required selectors assistantId, aiGuardrailId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members aiGuardrailVersionSummaries, nextToken. Pinned purpose: Lists AI Guardrail versions.",
        ),
        (
            "ListAIGuardrails",
            "Required selectors assistantId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members aiGuardrailSummaries, nextToken. Pinned purpose: Lists the AI Guardrails available on the Amazon Q in Connect assistant.",
        ),
        (
            "ListContentAssociations",
            "Required selectors knowledgeBaseId, contentId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members contentAssociationSummaries, nextToken. Pinned purpose: Lists the content associations. For more information about content associations--what they are and when they are used--see Integrate Amazon Q in Connect with step-by-step guides in the Connect Customer Administrator Guide .",
        ),
    ],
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
