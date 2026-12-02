use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetCell",
            "Required selectors CellName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members CellArn, CellName, Cells, ParentReadinessScopes, Tags. Pinned purpose: Gets information about a cell including cell name, cell Amazon Resource Name (ARN), ARNs of nested cells for this cell, and a list of those cell ARNs with their associated recovery group ARNs.",
        ),
        (
            "GetReadinessCheck",
            "Required selectors ReadinessCheckName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ReadinessCheckArn, ReadinessCheckName, ResourceSet, Tags. Pinned purpose: Gets details about a readiness check.",
        ),
        (
            "GetRecoveryGroup",
            "Required selectors RecoveryGroupName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members Cells, RecoveryGroupArn, RecoveryGroupName, Tags. Pinned purpose: Gets details about a recovery group, including a list of the cells that are included in it.",
        ),
        (
            "GetResourceSet",
            "Required selectors ResourceSetName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members ResourceSetArn, ResourceSetName, ResourceSetType, Resources, Tags. Pinned purpose: Displays the details about a resource set, including a list of the resources in the set.",
        ),
        (
            "ListCells",
            "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.",
        ),
        (
            "ListCrossAccountAuthorizations",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members CrossAccountAuthorizations, NextToken. Pinned request/ownership contract: Lists the cross-account readiness authorizations that are in place for an account.",
        ),
        (
            "ListReadinessChecks",
            "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.",
        ),
        (
            "ListRecoveryGroups",
            "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.",
        ),
        (
            "ListResourceSets",
            "route53-recovery-readiness has fixed control-plane routing (us-west-2), while the pinned endpoint rules are parameterized by Region and Account/HomeRegion uses caller home. Requires service-specific fixed routing; regional fan-out would misstate scope or fail.",
        ),
        (
            "ListTagsForResources",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: ResourceArn. Pinned purpose: Lists the tags for a resource.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateCell",
                "CreateCrossAccountAuthorization",
                "CreateReadinessCheck",
                "CreateRecoveryGroup",
                "CreateResourceSet",
                "DeleteCell",
                "DeleteCrossAccountAuthorization",
                "DeleteReadinessCheck",
                "DeleteRecoveryGroup",
                "DeleteResourceSet",
                "TagResource",
                "UntagResource",
                "UpdateCell",
                "UpdateReadinessCheck",
                "UpdateRecoveryGroup",
                "UpdateResourceSet",
            ],
        ),
        (DenyReason::ReferenceData, &["ListRules"]),
    ],
};
