use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetRetriever",
            "Required selectors applicationId, retrieverId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members applicationId, retrieverId, retrieverArn, type, status, displayName, configuration, roleArn, createdAt, updatedAt. Pinned purpose: Gets information about an existing retriever used by an Amazon Q Business application.",
        ),
        (
            "ListDocuments",
            "Required selectors applicationId, indexId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members documentDetailList, nextToken. Pinned purpose: A list of documents attached to an index.",
        ),
        (
            "ListGroups",
            "Required selectors applicationId, indexId, updatedEarlierThan are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, items. Pinned purpose: Provides a list of groups that are mapped to users.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "AssociatePermission",
                "BatchDeleteDocument",
                "BatchPutDocument",
                "CancelSubscription",
                "Chat",
                "ChatSync",
                "CreateAnonymousWebExperienceUrl",
                "CreateApplication",
                "CreateChatResponseConfiguration",
                "CreateDataAccessor",
                "CreateDataSource",
                "CreateIndex",
                "CreatePlugin",
                "CreateRetriever",
                "CreateSubscription",
                "CreateUser",
                "CreateWebExperience",
                "DeleteApplication",
                "DeleteAttachment",
                "DeleteChatControlsConfiguration",
                "DeleteChatResponseConfiguration",
                "DeleteConversation",
                "DeleteDataAccessor",
                "DeleteDataSource",
                "DeleteGroup",
                "DeleteIndex",
                "DeletePlugin",
                "DeleteRetriever",
                "DeleteUser",
                "DeleteWebExperience",
                "DisassociatePermission",
            ],
        ),
        (DenyReason::Content, &["GetDocumentContent", "GetMedia"]),
    ],
};
