use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeQAppPermissions",
            "Required selectors instanceId, appId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members resourceArn, appId, permissions. Pinned purpose: Describes read permissions for a Amazon Q App in Amazon Q Business application environment instance.",
        ),
        (
            "GetLibraryItem",
            "Required selectors instanceId, libraryItemId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members libraryItemId, appId, appVersion, categories, status, createdAt, createdBy, updatedAt, updatedBy, ratingCount, isRatedByUser, userCount, isVerified. Pinned purpose: Retrieves details about a library item for an Amazon Q App, including its metadata, categories, ratings, and usage statistics.",
        ),
        (
            "GetQApp",
            "Required selectors instanceId, appId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members appId, appArn, title, description, initialPrompt, appVersion, status, createdAt, createdBy, updatedAt, updatedBy, requiredCapabilities, appDefinition. Pinned purpose: Retrieves the full details of an Q App, including its definition specifying the cards and flow.",
        ),
        (
            "GetQAppSession",
            "Required selectors instanceId, sessionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members sessionId, sessionArn, sessionName, appVersion, latestPublishedAppVersion, status, cardStatus, userIsHost. Pinned purpose: Retrieves the current state and results for an active session of an Amazon Q App.",
        ),
        (
            "GetQAppSessionMetadata",
            "Required selectors instanceId, sessionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members sessionId, sessionArn, sessionName, sharingConfiguration, sessionOwner. Pinned purpose: Retrieves the current configuration of a Q App session.",
        ),
        (
            "ListCategories",
            "Required selectors instanceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members categories. Pinned purpose: Lists the categories of a Amazon Q Business application environment instance. For more information, see Custom labels for Amazon Q Apps .",
        ),
        (
            "ListLibraryItems",
            "Required selectors instanceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members libraryItems, nextToken. Pinned purpose: Lists the library items for Amazon Q Apps that are published and available for users in your Amazon Web Services account.",
        ),
        (
            "ListQAppSessionData",
            "Required selectors instanceId, sessionId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members sessionId, sessionArn, sessionData, nextToken. Pinned purpose: Lists the collected data of a Q App data collection session.",
        ),
        (
            "ListQApps",
            "Required selectors instanceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members apps, nextToken. Pinned purpose: Lists the Amazon Q Apps owned by or associated with the user either because they created it or because they used it from the library in the past. The user identity is extracted from the credentials used to invoke this operation..",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceARN. Pinned purpose: Lists the tags associated with an Amazon Q Apps resource.",
        ),
        (
            "PredictQApp",
            "Required selectors instanceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members app, problemStatement. Pinned purpose: Generates an Amazon Q App definition based on either a conversation or a problem statement provided as input.The resulting app definition can be used to call CreateQApp . This API doesn't create Amazon Q Apps directly.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AssociateLibraryItemReview",
            "AssociateQAppWithUser",
            "BatchCreateCategory",
            "BatchDeleteCategory",
            "BatchUpdateCategory",
            "CreateLibraryItem",
            "CreatePresignedUrl",
            "CreateQApp",
            "DeleteLibraryItem",
            "DeleteQApp",
            "DisassociateLibraryItemReview",
            "DisassociateQAppFromUser",
            "ExportQAppSessionData",
            "ImportDocument",
            "StartQAppSession",
            "StopQAppSession",
            "TagResource",
            "UntagResource",
            "UpdateLibraryItem",
            "UpdateLibraryItemMetadata",
            "UpdateQApp",
            "UpdateQAppPermissions",
            "UpdateQAppSession",
            "UpdateQAppSessionMetadata",
        ],
    )],
};
