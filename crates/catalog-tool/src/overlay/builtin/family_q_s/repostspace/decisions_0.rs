use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetChannel",
            "Required selectors spaceId, channelId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members spaceId, channelId, channelName, channelDescription, createDateTime, deleteDateTime, channelRoles, channelStatus. Pinned purpose: Displays information about a channel in a private re:Post.",
        ),
        (
            "GetSpace",
            "Required selectors spaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members spaceId, arn, name, status, configurationStatus, clientId, identityStoreId, applicationArn, description, vanityDomainStatus, vanityDomain, randomDomain, customerRoleArn, createDateTime, deleteDateTime, tier, storageLimit, userAdmins, groupAdmins, roles, userKMSKey, userCount, contentSize, supportedEmailDomains. Pinned purpose: Displays information about the AWS re:Post Private private re:Post.",
        ),
        (
            "ListChannels",
            "Required selectors spaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members channels, nextToken. Pinned purpose: Returns the list of channel within a private re:Post with some information about each channel.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns the tags that are associated with the AWS re:Post Private resource specified by the resourceArn. The only resource that can be tagged is a private re:Post.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "BatchAddChannelRoleToAccessors",
            "BatchAddRole",
            "BatchRemoveChannelRoleFromAccessors",
            "BatchRemoveRole",
            "CreateChannel",
            "CreateSpace",
            "DeleteSpace",
            "DeregisterAdmin",
            "RegisterAdmin",
            "SendInvites",
            "TagResource",
            "UntagResource",
            "UpdateChannel",
            "UpdateSpace",
        ],
    )],
};
