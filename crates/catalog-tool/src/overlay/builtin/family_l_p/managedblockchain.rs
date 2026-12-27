use super::policy::{Group, Id, Input, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CreateAccessor,
            CreateMember,
            CreateNetwork,
            CreateNode,
            CreateProposal,
            DeleteAccessor,
            DeleteMember,
            DeleteNode,
            RejectInvitation,
            TagResource,
            UntagResource,
            UpdateMember,
            UpdateNode,
            VoteOnProposal
        ],
        DenyReason::Mutating,
    ),
    Group::deny(ops![GetAccessor], DenyReason::Secret),
    Group::context(ops![GetMember], "NetworkId, MemberId"),
    Group::context(ops![GetNetwork, ListNodes, ListProposals], "NetworkId"),
    Group::context(ops![GetNode], "NetworkId, NodeId"),
    Group::context(
        ops![GetProposal, ListProposalVotes],
        "NetworkId, ProposalId",
    ),
    Group::summary(ops![ListInvitations]),
    Group::context(ops![ListTagsForResource], "ResourceArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListAccessors",
        "Accessors",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Id", "Type", "Status", "NetworkType"],
        None,
    ),
    Resource::regional_inventory(
        "ListNetworks",
        "Networks",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Id", "Name", "Status"],
        None,
    ),
    Resource {
        bindings: &[("NetworkId", "ListNetworks", "Id")],
        fixed: &[Input::Boolean("IsOwned", true)],
        ..Resource::regional_inventory(
            "ListMembers",
            "Members",
            Id::Arn("Arn"),
            Some(("NextToken", "NextToken")),
            &["Arn", "Id", "Name", "Status"],
            None,
        )
    },
];

define_overlay!("managedblockchain", GROUPS, RESOURCES);
