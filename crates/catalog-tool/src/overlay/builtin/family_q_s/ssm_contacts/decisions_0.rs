use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListPageReceipts",
            "receipt identity requires ReceiptTime; timestamp identity representation is unsupported",
        ),
        (
            "ListRotationShifts",
            "Computed shifts over a supplied time range are not stored inventory; the shift type alone does not identify a shift.",
        ),
        (
            "ActivateContactChannel",
            "Required selectors ContactChannelId, ActivationCode are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: Activates a contact's contact channel. Incident Manager can't engage a contact until the contact channel has been activated.",
        ),
        (
            "DeactivateContactChannel",
            "Required selectors ContactChannelId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members . Pinned purpose: To no longer receive Incident Manager engagements to a contact channel, you can deactivate the channel.",
        ),
        (
            "DescribeEngagement",
            "Required selectors EngagementId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ContactArn, EngagementArn, Sender, Subject, Content, PublicSubject, PublicContent, IncidentId, StartTime, StopTime. Pinned purpose: Incident Manager uses engagements to engage contacts and escalation plans during an incident. Use this command to describe the engagement that occurred during an incident.",
        ),
        (
            "DescribePage",
            "Required selectors PageId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members PageArn, EngagementArn, ContactArn, Sender, Subject, Content, PublicSubject, PublicContent, IncidentId, SentTime, ReadTime, DeliveryTime. Pinned purpose: Lists details of the engagement to a contact channel.",
        ),
        (
            "GetContact",
            "Required selectors ContactId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ContactArn, Alias, DisplayName, Type, Plan. Pinned purpose: Retrieves information about the specified contact or escalation plan.",
        ),
        (
            "GetContactChannel",
            "Required selectors ContactChannelId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ContactArn, ContactChannelArn, Name, Type, DeliveryAddress, ActivationStatus. Pinned purpose: List details about a specific contact channel.",
        ),
        (
            "GetContactPolicy",
            "Required selectors ContactArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ContactArn, Policy. Pinned purpose: Retrieves the resource policies attached to the specified contact or escalation plan.",
        ),
        (
            "GetRotation",
            "Required selectors RotationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RotationArn, Name, ContactIds, StartTime, TimeZoneId, Recurrence. Pinned purpose: Retrieves information about an on-call rotation.",
        ),
        (
            "GetRotationOverride",
            "Required selectors RotationId, RotationOverrideId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RotationOverrideId, RotationArn, NewContactIds, StartTime, EndTime, CreateTime. Pinned purpose: Retrieves information about an override to an on-call rotation.",
        ),
        (
            "ListPreviewRotationShifts",
            "Required selectors EndTime, Members, TimeZoneId, Recurrence are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members RotationShifts, NextToken. Pinned purpose: Returns a list of shifts based on rotation configuration parameters. The Incident Manager primarily uses this operation to populate the Preview calendar. It is not typically run by end users.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceARN. Pinned purpose: Lists the tags of a contact, escalation plan, rotation, or on-call schedule.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AcceptPage",
            "CreateContact",
            "CreateContactChannel",
            "CreateRotation",
            "CreateRotationOverride",
            "DeleteContact",
            "DeleteContactChannel",
            "DeleteRotation",
            "DeleteRotationOverride",
            "PutContactPolicy",
            "SendActivationCode",
            "StartEngagement",
            "StopEngagement",
            "TagResource",
            "UntagResource",
            "UpdateContact",
            "UpdateContactChannel",
            "UpdateRotation",
        ],
    )],
};
