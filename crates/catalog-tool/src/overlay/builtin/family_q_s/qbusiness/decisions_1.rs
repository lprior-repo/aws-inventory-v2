use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[],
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
