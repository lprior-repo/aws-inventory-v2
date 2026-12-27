use super::policy::{Id, Resource};
use crate::classes::DenyReason;

define_overlay! { "mpa", &[
    inventory!(Region "ListApprovalTeams", "ApprovalTeams", Id::Arn("Arn"), Next,
        &["Arn", "Name", "Status"]),
    inventory!(Region "ListIdentitySources", "IdentitySources", Id::Arn("IdentitySourceArn"), Next,
        &["IdentitySourceArn", "IdentitySourceType", "Status"]),
];
    deny(DenyReason::Mutating) => [
        CancelSession, CreateApprovalTeam, CreateIdentitySource, DeleteIdentitySource,
        DeleteInactiveApprovalTeamVersion, StartActiveApprovalTeamDeletion,
        StartApprovalTeamBaseline, TagResource, UntagResource, UpdateApprovalTeam,
    ],
    context("Arn") => [GetApprovalTeam],
    context("IdentitySourceArn") => [GetIdentitySource],
    context("PolicyVersionArn") => [GetPolicyVersion],
    context("ResourceArn, PolicyName, PolicyType") => [GetResourcePolicy],
    context("SessionArn") => [GetSession],
    summary => [ListPolicies],
    context("PolicyArn") => [ListPolicyVersions],
    context("ResourceArn") => [ListResourcePolicies, ListTagsForResource],
    context("ApprovalTeamArn") => [ListSessions],
}
