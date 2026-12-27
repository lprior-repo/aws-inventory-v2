use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = decision_groups! {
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
};

const RESOURCES: &[Resource] = &[
    inventory!(Region "ListApprovalTeams", "ApprovalTeams", Id::Arn("Arn"), Next,
        &["Arn", "Name", "Status"]),
    inventory!(Region "ListIdentitySources", "IdentitySources", Id::Arn("IdentitySourceArn"), Next,
        &["IdentitySourceArn", "IdentitySourceType", "Status"]),
];

define_overlay!("mpa", GROUPS, RESOURCES);
