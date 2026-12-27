use super::policy::{Group, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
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
        DenyReason::Mutating,
    ),
    Group::defer(
        &[
            "GetRelationship",
            "ListChannelHandshakes",
            "ListProgramManagementAccounts",
            "ListRelationships",
            "ListTagsForResource",
        ],
        "Relationship listing requires catalog selection not enumerated by the pinned model; do not guess a production or sandbox catalog.",
    ),
    Group::defer(
        &["GetChannelContract", "ListChannelContracts"],
        "Channel-contract responses are secret-bearing and have no reviewed metadata-only inventory projection.",
    ),
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("partnercentral-channel", GROUPS, &[])
}
