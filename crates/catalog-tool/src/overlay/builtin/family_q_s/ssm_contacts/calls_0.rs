use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListContacts",
        items: "Contacts",
        identity: ResourceIdentity::Arn("ContactArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListRotations",
        items: "Rotations",
        identity: ResourceIdentity::Arn("RotationArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListEngagements",
        items: "Engagements",
        identity: ResourceIdentity::Arn("EngagementArn"),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListContactChannels",
        items: "ContactChannels",
        identity: ResourceIdentity::Arn("ContactChannelArn"),
        input: &[Input::Parent("ContactId", "ListContacts", "ContactArn")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListPagesByContact",
        items: "Pages",
        identity: ResourceIdentity::Arn("PageArn"),
        input: &[Input::Parent("ContactId", "ListContacts", "ContactArn")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListPagesByEngagement",
        items: "Pages",
        identity: ResourceIdentity::Arn("PageArn"),
        input: &[Input::Parent(
            "EngagementId",
            "ListEngagements",
            "EngagementArn",
        )],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListPageResolutions",
        items: "PageResolutions",
        identity: ResourceIdentity::Correlated("PageId", &["ContactArn", "Type"]),
        input: &[Input::Parent("PageId", "ListPagesByEngagement", "PageArn")],
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListRotationOverrides",
        items: "RotationOverrides",
        identity: ResourceIdentity::Key(&["RotationOverrideId"]),
        input: &[
            Input::Parent("RotationId", "ListRotations", "RotationArn"),
            Input::Timestamp("StartTime", 0, 0),
            Input::Timestamp("EndTime", 4_102_444_800, 0),
        ],
        ..Inventory::NEXT_REGION
    },
];
