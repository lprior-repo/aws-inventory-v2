use super::super::construction::{Input, Inventory, arn, correlated, key};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListContacts", "Contacts", "ContactArn"),
    arn("ListRotations", "Rotations", "RotationArn"),
    arn("ListEngagements", "Engagements", "EngagementArn"),
    arn(
        "ListContactChannels",
        "ContactChannels",
        "ContactChannelArn",
    )
    .input(&[Input::Parent("ContactId", "ListContacts", "ContactArn")]),
    arn("ListPagesByContact", "Pages", "PageArn").input(&[Input::Parent(
        "ContactId",
        "ListContacts",
        "ContactArn",
    )]),
    arn("ListPagesByEngagement", "Pages", "PageArn").input(&[Input::Parent(
        "EngagementId",
        "ListEngagements",
        "EngagementArn",
    )]),
    correlated(
        "ListPageResolutions",
        "PageResolutions",
        "PageId",
        &["ContactArn", "Type"],
    )
    .input(&[Input::Parent("PageId", "ListPagesByEngagement", "PageArn")]),
    key(
        "ListRotationOverrides",
        "RotationOverrides",
        &["RotationOverrideId"],
    )
    .input(&[
        Input::Parent("RotationId", "ListRotations", "RotationArn"),
        Input::Timestamp("StartTime", 0, 0),
        Input::Timestamp("EndTime", 4_102_444_800, 0),
    ]),
];
