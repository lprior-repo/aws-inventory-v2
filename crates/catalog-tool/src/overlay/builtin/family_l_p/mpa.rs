use super::policy::{Group, Id, Resource, compile};
use crate::overlay::Scope;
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
    Group::defer(
        &["GetApprovalTeam"],
        "Expansion requires request context (Arn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetIdentitySource"],
        "Expansion requires request context (IdentitySourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetPolicyVersion"],
        "Expansion requires request context (PolicyVersionArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetResourcePolicy"],
        "Expansion requires request context (ResourceArn, PolicyName, PolicyType); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["GetSession"],
        "Expansion requires request context (SessionArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListPolicies"],
        "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract.",
    ),
    Group::defer(
        &["ListPolicyVersions"],
        "Expansion requires request context (PolicyArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListResourcePolicies", "ListTagsForResource"],
        "Expansion requires request context (ResourceArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
    Group::defer(
        &["ListSessions"],
        "Expansion requires request context (ApprovalTeamArn); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
    ),
];

const RESOURCES: &[Resource] = &[
    Resource {
        operation: "ListApprovalTeams",
        items: "ApprovalTeams",
        id: Id::Arn("Arn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["Arn", "Name", "Status"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
    Resource {
        operation: "ListIdentitySources",
        items: "IdentitySources",
        id: Id::Arn("IdentitySourceArn"),
        scope: Scope::Region,
        tokens: Some(("NextToken", "NextToken")),
        query: &["IdentitySourceArn", "IdentitySourceType", "Status"],
        tags: None,
        bindings: &[],
        fixed: &[],
    },
];

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    compile("mpa", GROUPS, RESOURCES)
}
