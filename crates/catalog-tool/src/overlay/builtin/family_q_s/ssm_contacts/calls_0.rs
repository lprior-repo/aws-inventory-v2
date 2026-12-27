use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListContacts",
        "Contacts",
        "ContactArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListRotations",
        "Rotations",
        "RotationArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListEngagements",
        "Engagements",
        "EngagementArn",
        Inventory::NEXT_REGION,
    ),
    Inventory::arn(
        "ListContactChannels",
        "ContactChannels",
        "ContactChannelArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("ContactId", "ListContacts", "ContactArn")]),
    Inventory::arn(
        "ListPagesByContact",
        "Pages",
        "PageArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("ContactId", "ListContacts", "ContactArn")]),
    Inventory::arn(
        "ListPagesByEngagement",
        "Pages",
        "PageArn",
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "EngagementId",
        "ListEngagements",
        "EngagementArn",
    )]),
    Inventory::correlated(
        "ListPageResolutions",
        "PageResolutions",
        "PageId",
        &["ContactArn", "Type"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent("PageId", "ListPagesByEngagement", "PageArn")]),
    Inventory::key(
        "ListRotationOverrides",
        "RotationOverrides",
        &["RotationOverrideId"],
        Inventory::NEXT_REGION,
    )
    .input(&[
        Input::Parent("RotationId", "ListRotations", "RotationArn"),
        Input::Timestamp("StartTime", 0, 0),
        Input::Timestamp("EndTime", 4_102_444_800, 0),
    ]),
];
