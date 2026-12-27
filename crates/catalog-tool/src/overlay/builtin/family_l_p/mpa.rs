use super::policy::{Group, Id, Resource};
use crate::classes::DenyReason;

use crate::overlay::{NameError, ServiceOverlay};
const GROUPS: &[Group] = &[
    Group::deny(
        ops![
            CancelSession,
            CreateApprovalTeam,
            CreateIdentitySource,
            DeleteIdentitySource,
            DeleteInactiveApprovalTeamVersion,
            StartActiveApprovalTeamDeletion,
            StartApprovalTeamBaseline,
            TagResource,
            UntagResource,
            UpdateApprovalTeam
        ],
        DenyReason::Mutating,
    ),
    Group::context(ops![GetApprovalTeam], "Arn"),
    Group::context(ops![GetIdentitySource], "IdentitySourceArn"),
    Group::context(ops![GetPolicyVersion], "PolicyVersionArn"),
    Group::context(
        ops![GetResourcePolicy],
        "ResourceArn, PolicyName, PolicyType",
    ),
    Group::context(ops![GetSession], "SessionArn"),
    Group::summary(ops![ListPolicies]),
    Group::context(ops![ListPolicyVersions], "PolicyArn"),
    Group::context(
        ops![ListResourcePolicies, ListTagsForResource],
        "ResourceArn",
    ),
    Group::context(ops![ListSessions], "ApprovalTeamArn"),
];

const RESOURCES: &[Resource] = &[
    Resource::regional_inventory(
        "ListApprovalTeams",
        "ApprovalTeams",
        Id::Arn("Arn"),
        Some(("NextToken", "NextToken")),
        &["Arn", "Name", "Status"],
        None,
    ),
    Resource::regional_inventory(
        "ListIdentitySources",
        "IdentitySources",
        Id::Arn("IdentitySourceArn"),
        Some(("NextToken", "NextToken")),
        &["IdentitySourceArn", "IdentitySourceType", "Status"],
        None,
    ),
];

define_overlay!("mpa", GROUPS, RESOURCES);
