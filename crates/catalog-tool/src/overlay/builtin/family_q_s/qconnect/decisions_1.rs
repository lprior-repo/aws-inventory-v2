use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[(
        "ListTagsForResource",
        "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for the specified resource.",
    )],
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
