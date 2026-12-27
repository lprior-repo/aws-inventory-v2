use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
    deny(DenyReason::Mutating) => [
        AcceptChannelHandshake, CancelChannelHandshake, CancelChannelContract,
        CreateChannelHandshake, CreateChannelContract, CreateProgramManagementAccount,
        CreateRelationship, DeleteProgramManagementAccount, DeleteRelationship,
        RejectChannelHandshake, TagResource, UntagResource, UpdateProgramManagementAccount,
        UpdateRelationship,
    ],
    defer("Relationship listing requires catalog selection not enumerated by the pinned model; do not guess a production or sandbox catalog.") => [
        GetRelationship, ListChannelHandshakes, ListProgramManagementAccounts, ListRelationships,
        ListTagsForResource,
    ],
    defer("Channel-contract responses are secret-bearing and have no reviewed metadata-only inventory projection.") => [
        GetChannelContract, ListChannelContracts,
    ],
};

define_overlay!("partnercentral-channel", GROUPS, &[]);
