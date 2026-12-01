use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, OverlayClass, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group {
        operations: &[
            "AcceptChannelHandshake",
            "CancelChannelHandshake",
            "CancelChannelContract",
            "CreateChannelHandshake",
            "CreateChannelContract",
            "CreateProgramManagementAccount",
            "CreateRelationship",
            "DeleteProgramManagementAccount",
            "DeleteRelationship",
            "RejectChannelHandshake",
            "TagResource",
            "UntagResource",
            "UpdateProgramManagementAccount",
            "UpdateRelationship",
        ],
        class: OverlayClass::Deny(DenyReason::Mutating),
        reason: None,
    },
    Group {
        operations: &[
            "GetRelationship",
            "ListChannelHandshakes",
            "ListProgramManagementAccounts",
            "ListRelationships",
            "ListTagsForResource",
        ],
        class: OverlayClass::Defer,
        reason: Some(
            "Relationship listing requires catalog selection not enumerated by the pinned model; do not guess a production or sandbox catalog.",
        ),
    },
    Group {
        operations: &["GetChannelContract", "ListChannelContracts"],
        class: OverlayClass::Defer,
        reason: Some(
            "Channel-contract responses are secret-bearing and have no reviewed metadata-only inventory projection.",
        ),
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-channel", GROUPS, &[])
}
