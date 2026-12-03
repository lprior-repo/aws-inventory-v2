use super::super::lowering;
use crate::classes::DenyReason;
use crate::overlay::{NameError, OperationOverlay};

pub(super) fn operations() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListOrganizationalUnitsForParent",
            lowering::deferred(
                "Required ParentId must start at ListRoots.Id and recursively consume returned OrganizationalUnits.Id. The schema permits one nonrecursive source and rejects self-bindings/cycles; a roots-only grant silently misses nested OUs. Need bounded recursive union traversal, duplicate/cycle detection and preserved ParentId for hierarchy edges. Items provide Arn identity.",
            ),
        ),
        (
            "ListParents",
            lowering::deferred(
                "Required ChildId needs the union of all ListAccounts.Id and recursively discovered OU Id values. Parents items contain only parent Id and Type, not the queried child. Parent identity alone merges distinct memberships. Need source unions plus request-child identity/edge context and single-parent validation; binding accounts only would omit OU-parent relationships.",
            ),
        ),
        (
            "ListPolicies",
            lowering::deferred(
                "Required Filter is a scalar PolicyType with 15 modeled values. Need reviewed scalar enum fan-out; a fixed string array is not a valid Filter. ListRoots.PolicyTypes exposes enabled root types, not an exhaustive stored-policy source for every modeled type. Policies items provide Arn identity once all types can be enumerated.",
            ),
        ),
        (
            "ListPoliciesForTarget",
            lowering::deferred(
                "Required TargetId needs roots, accounts and recursively discovered OUs; required Filter needs all 15 scalar PolicyType values. Policies items omit TargetId, so policy attachment edges require request-target context. Need source unions, complete OU traversal, scalar enum fan-out and contextual relationships; no one-target or one-type narrowing.",
            ),
        ),
        (
            "ListTagsForResource",
            lowering::deferred(
                "ResourceId documentation covers accounts, roots, OUs and policies; modeled TaggableResourceId additionally accepts resource-policy and responsibility-transfer IDs. Complete source union is unavailable. Tags items contain only Key and Value, so identity and resource-tag attachment must preserve the queried ResourceId; a Key-only identity collides across resources. NextToken pagination has no MaxResults member.",
            ),
        ),
        (
            "ListTargetsForPolicy",
            lowering::deferred(
                "Required PolicyId depends on exhaustive ListPolicies discovery, currently blocked by scalar enum fan-out. Targets items provide target Arn but omit PolicyId; policy-target attachment edges require preserved request-policy context rather than merging attachments by target ARN.",
            ),
        ),
        ("DescribeHandshake", lowering::denied(DenyReason::Content)),
        (
            "ListHandshakesForAccount",
            lowering::denied(DenyReason::Content),
        ),
        (
            "ListHandshakesForOrganization",
            lowering::denied(DenyReason::Content),
        ),
        ("AcceptHandshake", lowering::denied(DenyReason::Mutating)),
        ("AttachPolicy", lowering::denied(DenyReason::Mutating)),
        ("CancelHandshake", lowering::denied(DenyReason::Mutating)),
        ("CloseAccount", lowering::denied(DenyReason::Mutating)),
        ("CreateAccount", lowering::denied(DenyReason::Mutating)),
        (
            "CreateGovCloudAccount",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreateOrganization", lowering::denied(DenyReason::Mutating)),
        (
            "CreateOrganizationalUnit",
            lowering::denied(DenyReason::Mutating),
        ),
        ("CreatePolicy", lowering::denied(DenyReason::Mutating)),
        ("DeclineHandshake", lowering::denied(DenyReason::Mutating)),
        ("DeleteOrganization", lowering::denied(DenyReason::Mutating)),
    ])
}
