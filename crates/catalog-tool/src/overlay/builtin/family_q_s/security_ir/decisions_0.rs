use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "BatchGetMemberAccountDetails",
            "Required selectors membershipId, accountIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members items, errors. Pinned purpose: Provides information on whether the supplied account IDs are associated with a membership. AWS account ID's may appear less than 12 characters and need to be zero-prepended. An example would be 123123123 which is nine digits, and with zero-prepend wo",
        ),
        (
            "CloseCase",
            "Required selectors caseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members caseStatus, closedDate. Pinned purpose: Closes an existing case.",
        ),
        (
            "GetFindingMetrics",
            "Required selectors membershipId, startDate, endDate are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members findingsIngestedSecurityHub, findingsIngestedGuardDuty, findingsTriaged, findingsTriagedFalsePositive, findingsInvestigated, findingsInvestigatedFalsePositive, findingsEscalated, findingsEscalatedFalsePositive, findingsTruePositive, findingsInvestigatedInProgress, findingsEscalatedInProgress. Pinned purpose: Returns finding-lifecycle metrics for a membership over a date range.",
        ),
        (
            "GetMembership",
            "Required selectors membershipId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members membershipId, accountId, region, membershipName, membershipArn, membershipStatus, membershipActivationTimestamp, membershipDeactivationTimestamp, customerType, numberOfAccountsCovered, incidentResponseTeam, optInFeatures, membershipAccountsConfigurations. Pinned purpose: Returns the attributes of a membership.",
        ),
        (
            "ListCaseEdits",
            "Required selectors caseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, items, total. Pinned purpose: Views the case history for edits made to a designated case.",
        ),
        (
            "ListComments",
            "Required selectors caseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, items, total. Pinned purpose: Returns comments for a designated case.",
        ),
        (
            "ListInvestigations",
            "Required selectors caseId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members nextToken, investigationActions. Pinned purpose: Investigation performed by an agent for a security incident...",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns currently configured tags on a resource.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CancelMembership",
                "CreateCase",
                "CreateCaseComment",
                "CreateMembership",
                "SendFeedback",
                "TagResource",
                "UntagResource",
                "UpdateCase",
                "UpdateCaseComment",
                "UpdateCaseStatus",
                "UpdateMembership",
                "UpdateResolverType",
            ],
        ),
        (
            DenyReason::Content,
            &[
                "GetCase",
                "GetCaseAttachmentDownloadUrl",
                "GetCaseAttachmentUploadUrl",
                "ListCases",
            ],
        ),
    ],
};
