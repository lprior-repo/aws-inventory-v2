use super::policy::{Id, Input, Resource};
use crate::classes::DenyReason;

define_overlay! { "managedblockchain", &[
    inventory!(Region "ListAccessors", "Accessors", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Type", "Status", "NetworkType"]),
    inventory!(Region "ListNetworks", "Networks", Id::Arn("Arn"), Next,
        &["Arn", "Id", "Name", "Status"]),
    Resource {
        bindings: &[("NetworkId", "ListNetworks", "Id")],
        fixed: &[Input::Boolean("IsOwned", true)],
        ..inventory!(Region "ListMembers", "Members", Id::Arn("Arn"), Next,
            &["Arn", "Id", "Name", "Status"])
    },
];
    deny(DenyReason::Mutating) => [
        CreateAccessor, CreateMember, CreateNetwork, CreateNode, CreateProposal, DeleteAccessor,
        DeleteMember, DeleteNode, RejectInvitation, TagResource, UntagResource, UpdateMember,
        UpdateNode, VoteOnProposal,
    ],
    deny(DenyReason::Secret) => [GetAccessor],
    context("NetworkId, MemberId") => [GetMember],
    context("NetworkId") => [GetNetwork, ListNodes, ListProposals],
    context("NetworkId, NodeId") => [GetNode],
    context("NetworkId, ProposalId") => [GetProposal, ListProposalVotes],
    summary => [ListInvitations],
    context("ResourceArn") => [ListTagsForResource],
}
