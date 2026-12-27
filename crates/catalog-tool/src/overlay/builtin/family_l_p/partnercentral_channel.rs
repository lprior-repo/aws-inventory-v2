use super::policy::Group;
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            AcceptChannelHandshake,
            CancelChannelHandshake,
            CancelChannelContract,
            CreateChannelHandshake,
            CreateChannelContract,
            CreateProgramManagementAccount,
            CreateRelationship,
            DeleteProgramManagementAccount,
            DeleteRelationship,
            RejectChannelHandshake,
            TagResource,
            UntagResource,
            UpdateProgramManagementAccount,
            UpdateRelationship
        ],
        DenyReason::Mutating,
    ),
    Group::defer(
        ops![
            GetRelationship,
            ListChannelHandshakes,
            ListProgramManagementAccounts,
            ListRelationships,
            ListTagsForResource
        ],
        "Relationship listing requires catalog selection not enumerated by the pinned model; do not guess a production or sandbox catalog.",
    ),
    Group::defer(
        ops![GetChannelContract, ListChannelContracts],
        "Channel-contract responses are secret-bearing and have no reviewed metadata-only inventory projection.",
    ),
];

define_overlay!("partnercentral-channel", GROUPS, &[]);
