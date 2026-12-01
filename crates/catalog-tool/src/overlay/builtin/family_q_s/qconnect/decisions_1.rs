use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListContents",
            "Required selectors knowledgeBaseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members contentSummaries, nextToken. Pinned purpose: Lists the content.",
        ),
        (
            "ListImportJobs",
            "Required selectors knowledgeBaseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members importJobSummaries, nextToken. Pinned purpose: Lists information about import jobs.",
        ),
        (
            "ListMessageTemplateVersions",
            "Required selectors knowledgeBaseId, messageTemplateId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members messageTemplateVersionSummaries, nextToken. Pinned purpose: Lists all the available versions for the specified Amazon Q in Connect message template.",
        ),
        (
            "ListMessageTemplates",
            "Required selectors knowledgeBaseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members messageTemplateSummaries, nextToken. Pinned purpose: Lists all the available Amazon Q in Connect message templates for the specified knowledge base.",
        ),
        (
            "ListMessages",
            "Required selectors assistantId, sessionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members messages, nextToken. Pinned purpose: Lists messages on an Amazon Q in Connect session.",
        ),
        (
            "ListModels",
            "Required selectors assistantId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members modelSummaries, nextToken. Pinned purpose: Lists the models available to an Amazon Q in Connect assistant in the assistant's Amazon Web Services Region. The available models are determined by the region of the specified assistant.",
        ),
        (
            "ListQuickResponses",
            "Required selectors knowledgeBaseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members quickResponseSummaries, nextToken. Pinned purpose: Lists information about quick response.",
        ),
        (
            "ListSpans",
            "Required selectors assistantId, sessionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members spans, nextToken. Pinned purpose: Retrieves AI agent execution traces for a session, providing granular visibility into agent orchestration flows, LLM interactions, and tool invocations.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for the specified resource.",
        ),
        (
            "QueryAssistant",
            "Required selectors assistantId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members results, nextToken. Pinned purpose: This API will be discontinued starting June 1, 2024. To receive generative responses after March 1, 2024, you will need to create a new Assistant in the Connect Customer console and integrate the Amazon Q in Connect JavaScript library (amazon-q-conne",
        ),
        (
            "RenderMessageTemplate",
            "Required selectors knowledgeBaseId, messageTemplateId, attributes are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members content, sourceConfigurationSummary, attributesNotInterpolated, attachments. Pinned purpose: Renders the Amazon Q in Connect message template based on the attribute values provided and generates the message content. For any variable present in the message template, if the attribute value is neither provided in the attribute request parameter",
        ),
        (
            "SearchContent",
            "Required selectors knowledgeBaseId, searchExpression are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members contentSummaries, nextToken. Pinned purpose: Searches for content in a specified knowledge base. Can be used to get a specific content resource by its name.",
        ),
        (
            "SearchMessageTemplates",
            "Required selectors knowledgeBaseId, searchExpression are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members results, nextToken. Pinned purpose: Searches for Amazon Q in Connect message templates in the specified knowledge base.",
        ),
        (
            "SearchQuickResponses",
            "Required selectors knowledgeBaseId, searchExpression are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members results, nextToken. Pinned purpose: Searches existing Amazon Q in Connect quick responses in an Amazon Q in Connect knowledge base.",
        ),
        (
            "SearchSessions",
            "Required selectors assistantId, searchExpression are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members sessionSummaries, nextToken. Pinned purpose: Searches for sessions.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "NotifyRecommendationsReceived",
                "PutFeedback",
                "RegisterAssistantReplicaKey",
                "RegisterKnowledgeBaseReplicaKey",
                "RemoveAssistantAIAgent",
                "RemoveKnowledgeBaseTemplateUri",
                "SendMessage",
                "StartContentUpload",
                "StartImportJob",
                "TagResource",
                "UntagResource",
                "UpdateAIAgent",
                "UpdateAIGuardrail",
                "UpdateAIPrompt",
                "UpdateAssistantAIAgent",
                "UpdateContent",
                "UpdateKnowledgeBaseTemplateUri",
                "UpdateMessageTemplate",
                "UpdateMessageTemplateMetadata",
                "UpdateQuickResponse",
                "UpdateSession",
                "UpdateSessionData",
            ],
        ),
        (DenyReason::Content, &["Retrieve"]),
    ],
};
