use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetDataLakeExceptionSubscription",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members subscriptionProtocol, notificationEndpoint, exceptionTimeToLive. Pinned request/ownership contract: Retrieves the protocol and endpoint that were provided when subscribing to Amazon SNS topics for exception notifications.",
        ),
        (
            "GetDataLakeOrganizationConfiguration",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members autoEnableNewAccount. Pinned request/ownership contract: Retrieves the configuration that will be automatically set up for accounts added to the organization after the organization has onboarded to Amazon Security Lake. This API does not take input parameters.",
        ),
        (
            "GetDataLakeSources",
            "Returns per-source accounts and Regions; this is not a locally scoped source resource root. Requires per-item account/Region association scope.",
        ),
        (
            "GetSubscriber",
            "Required selectors subscriberId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members subscriber. Pinned purpose: Retrieves the subscription information for the specified subscription ID. You can get information about a specific subscriber.",
        ),
        (
            "ListDataLakeExceptions",
            "Operational exception records have no stable resource ARN and can cover multiple Regions; resource identity and per-item routing cannot be inferred from the message.",
        ),
        (
            "ListLogSources",
            "Lists supported/selected log-source capabilities across accounts and Regions. A fixed local resource scope would misattribute cross-account/Region summaries.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Retrieves the tags (keys and values) that are associated with an Amazon Security Lake resource: a subscriber, or the data lake configuration for your Amazon Web Services account in a particular Amazon Web Services Region.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "CreateAwsLogSource",
            "CreateCustomLogSource",
            "CreateDataLake",
            "CreateDataLakeExceptionSubscription",
            "CreateDataLakeOrganizationConfiguration",
            "CreateSubscriber",
            "CreateSubscriberNotification",
            "DeleteAwsLogSource",
            "DeleteCustomLogSource",
            "DeleteDataLake",
            "DeleteDataLakeExceptionSubscription",
            "DeleteDataLakeOrganizationConfiguration",
            "DeleteSubscriber",
            "DeleteSubscriberNotification",
            "DeregisterDataLakeDelegatedAdministrator",
            "RegisterDataLakeDelegatedAdministrator",
            "TagResource",
            "UntagResource",
            "UpdateDataLake",
            "UpdateDataLakeExceptionSubscription",
            "UpdateSubscriber",
            "UpdateSubscriberNotification",
        ],
    )],
};
