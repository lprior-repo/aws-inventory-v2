use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListMessages",
            "Required selectors conversationId, applicationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members messages, nextToken. Pinned purpose: Gets a list of messages associated with an Amazon Q Business web experience.",
        ),
        (
            "ListPluginActions",
            "Required selectors applicationId, pluginId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, items. Pinned purpose: Lists configured Amazon Q Business actions for a specific plugin in an Amazon Q Business application.",
        ),
        (
            "ListPluginTypeActions",
            "Required selectors pluginType are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, items. Pinned purpose: Lists configured Amazon Q Business actions for any plugin type—both built-in and custom.",
        ),
        (
            "ListSubscriptions",
            "Required selectors applicationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, subscriptions. Pinned purpose: Lists all subscriptions created in an Amazon Q Business application.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceARN. Pinned purpose: Gets a list of tags associated with a specified resource. Amazon Q Business applications and data sources can have tags associated with them.",
        ),
    ],
    denied: &[
        (DenyReason::ReferenceData, &["ListPluginTypeMetadata"]),
        (
            DenyReason::Mutating,
            &[
                "PutFeedback",
                "PutGroup",
                "StartDataSourceSyncJob",
                "StopDataSourceSyncJob",
                "TagResource",
                "UntagResource",
                "UpdateApplication",
                "UpdateChatControlsConfiguration",
                "UpdateChatResponseConfiguration",
                "UpdateDataAccessor",
                "UpdateDataSource",
                "UpdateIndex",
                "UpdatePlugin",
                "UpdateRetriever",
                "UpdateSubscription",
                "UpdateUser",
                "UpdateWebExperience",
            ],
        ),
        (DenyReason::Content, &["SearchRelevantContent"]),
    ],
};
