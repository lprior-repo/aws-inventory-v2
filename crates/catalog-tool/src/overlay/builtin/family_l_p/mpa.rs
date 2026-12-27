use super::policy::{Group, Id, Resource, compile};
use crate::{
    classes::DenyReason,
    overlay::{NameError, ServiceOverlay},
};

const GROUPS: &[Group] = &[
    Group::deny(
        &[
            "CancelSession",
            "CreateApprovalTeam",
            "CreateIdentitySource",
            "DeleteIdentitySource",
            "DeleteInactiveApprovalTeamVersion",
            "StartActiveApprovalTeamDeletion",
            "StartApprovalTeamBaseline",
            "TagResource",
            "UntagResource",
            "UpdateApprovalTeam",
        ],
        DenyReason::Mutating,
    ),
    Group::context(&["GetApprovalTeam"], "Arn"),
    Group::context(&["GetIdentitySource"], "IdentitySourceArn"),
    Group::context(&["GetPolicyVersion"], "PolicyVersionArn"),
    Group::context(
        &["GetResourcePolicy"],
        "ResourceArn, PolicyName, PolicyType",
    ),
    Group::context(&["GetSession"], "SessionArn"),
    Group::summary(&["ListPolicies"]),
    Group::context(&["ListPolicyVersions"], "PolicyArn"),
    Group::context(
        &["ListResourcePolicies", "ListTagsForResource"],
        "ResourceArn",
    ),
    Group::context(&["ListSessions"], "ApprovalTeamArn"),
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

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mpa", GROUPS, RESOURCES)
}
