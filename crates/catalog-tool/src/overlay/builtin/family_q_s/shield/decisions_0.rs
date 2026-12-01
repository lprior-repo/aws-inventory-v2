use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "DescribeAttack",
            "Required selectors AttackId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Attack. Pinned purpose: Describes the details of a DDoS attack.",
        ),
        (
            "DescribeAttackStatistics",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members TimeRange, DataItems. Pinned request/ownership contract: Provides information about the number and type of attacks Shield has detected in the last year for all resources that belong to your account, regardless of whether you've defined Shield protections for them. This operation is available to Shield customers as well as to Shield Advanced customers. The operation returns data for the time range of midnight UTC, one year ago, to midnight UTC, today. For example, if the current time is 2020-10-26 15:39",
        ),
        (
            "DescribeDRTAccess",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members RoleArn, LogBucketList. Pinned request/ownership contract: Returns the current role and list of Amazon S3 log buckets used by the Shield Response Team (SRT) to access your Amazon Web Services account while assisting with attack mitigation.",
        ),
        (
            "DescribeEmergencyContactSettings",
            "Contains human emergency contact email/phone records, not resource configuration identity.",
        ),
        (
            "DescribeProtection",
            "Requires either ProtectionId or ResourceArn although both are optional in the pinned structure. ListProtections supplies the complete protection root.",
        ),
        (
            "DescribeProtectionGroup",
            "Required selectors ProtectionGroupId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ProtectionGroup. Pinned purpose: Returns the specification for the specified protection group.",
        ),
        (
            "DescribeSubscription",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members Subscription. Pinned request/ownership contract: Provides details about the Shield Advanced subscription for an account.",
        ),
        (
            "GetSubscriptionState",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members SubscriptionState. Pinned request/ownership contract: Returns the SubscriptionState , either Active or Inactive .",
        ),
        (
            "ListResourcesInProtectionGroup",
            "Required selectors ProtectionGroupId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ResourceArns, NextToken. Pinned purpose: Retrieves the resources that are included in the protection group.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Gets information about Amazon Web Services tags for a specified Amazon Resource Name (ARN) in Shield.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AssociateDRTLogBucket",
            "AssociateDRTRole",
            "AssociateHealthCheck",
            "AssociateProactiveEngagementDetails",
            "CreateProtection",
            "CreateProtectionGroup",
            "CreateSubscription",
            "DeleteProtection",
            "DeleteProtectionGroup",
            "DeleteSubscription",
            "DisableApplicationLayerAutomaticResponse",
            "DisableProactiveEngagement",
            "DisassociateDRTLogBucket",
            "DisassociateDRTRole",
            "DisassociateHealthCheck",
            "EnableApplicationLayerAutomaticResponse",
            "EnableProactiveEngagement",
            "TagResource",
            "UntagResource",
            "UpdateApplicationLayerAutomaticResponse",
            "UpdateEmergencyContactSettings",
            "UpdateProtectionGroup",
            "UpdateSubscription",
        ],
    )],
};
