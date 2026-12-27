use super::policy::{Group, Id, Input, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CreateAccessor",
            "CreateMember",
            "CreateNetwork",
            "CreateNode",
            "CreateProposal",
            "DeleteAccessor",
            "DeleteMember",
            "DeleteNode",
            "RejectInvitation",
            "TagResource",
            "UntagResource",
            "UpdateMember",
            "UpdateNode",
            "VoteOnProposal",
        ],
        DenyReason::Mutating,
    ),
    Group::deny(&["GetAccessor"], DenyReason::Secret),
    Group::context(&["GetMember"], "NetworkId, MemberId"),
    Group::context(&["GetNetwork", "ListNodes", "ListProposals"], "NetworkId"),
    Group::context(&["GetNode"], "NetworkId, NodeId"),
    Group::context(
        &["GetProposal", "ListProposalVotes"],
        "NetworkId, ProposalId",
    ),
    Group::summary(&["ListInvitations"]),
    Group::context(&["ListTagsForResource"], "ResourceArn"),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("managedblockchain", GROUPS, RESOURCES)
}
