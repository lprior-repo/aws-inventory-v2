use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListDiscoveredEndpoints",
            "Required selectors pentestJobId, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members discoveredEndpoints, nextToken. Pinned purpose: Returns a paginated list of endpoints discovered during a pentest job execution.",
        ),
        (
            "ListFindings",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members findingsSummaries, nextToken. Pinned purpose: Lists the security findings for a pentest job.",
        ),
        (
            "ListIntegratedResources",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members integratedResourceSummaries, nextToken. Pinned purpose: Lists the integrated resources for an agent space, optionally filtered by integration or resource type.",
        ),
        (
            "ListMemberships",
            "Required selectors applicationId, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members membershipSummaries, nextToken. Pinned purpose: Returns a paginated list of membership summaries for the specified agent space within an application.",
        ),
        (
            "ListPentestJobTasks",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members taskSummaries, nextToken. Pinned purpose: Returns a paginated list of task summaries for the specified pentest job, optionally filtered by step name or category.",
        ),
        (
            "ListPentestJobsForPentest",
            "Required selectors pentestId, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members pentestJobSummaries, nextToken. Pinned purpose: Returns a paginated list of pentest job summaries for the specified pentest configuration.",
        ),
        (
            "ListPentests",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members pentestSummaries, nextToken. Pinned purpose: Returns a paginated list of pentest summaries for the specified agent space.",
        ),
        (
            "ListSecurityRequirements",
            "Required selectors packId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members securityRequirementSummaries, nextToken. Pinned purpose: Lists security requirements within a pack.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Returns the tags associated with the specified resource.",
        ),
        (
            "ListThreatModelJobTasks",
            "Required selectors agentSpaceId, threatModelJobId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threatModelJobTaskSummaries, nextToken. Pinned purpose: Returns a paginated list of task summaries for the specified threat model job.",
        ),
        (
            "ListThreatModelJobs",
            "Required selectors threatModelId, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threatModelJobSummaries, nextToken. Pinned purpose: Returns a paginated list of threat model job summaries for the specified threat model.",
        ),
        (
            "ListThreatModels",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threatModelSummaries, nextToken. Pinned purpose: Returns a paginated list of threat model summaries for the specified agent space.",
        ),
        (
            "ListThreats",
            "Required selectors threatJobId, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threats, nextToken. Pinned purpose: Returns a paginated list of threats for a threat model job.",
        ),
        (
            "VerifyTargetDomain",
            "Required selectors targetDomainId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members targetDomainId, domainName, createdAt, updatedAt, verifiedAt, status, verificationStatusReason. Pinned purpose: Initiates verification of a target domain. This checks whether the domain ownership verification token has been properly configured.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "StartCodeRemediation",
            "StartCodeReviewJob",
            "StartPentestJob",
            "StartThreatModelJob",
            "StopCodeReviewJob",
            "StopPentestJob",
            "StopThreatModelJob",
            "TagResource",
            "UntagResource",
            "UpdateAgentSpace",
            "UpdateApplication",
            "UpdateCodeReview",
            "UpdateFinding",
            "UpdateIntegratedResources",
            "UpdateIntegration",
            "UpdatePentest",
            "UpdatePrivateConnectionCertificate",
            "UpdateSecurityRequirementPack",
            "UpdateTargetDomain",
            "UpdateThreat",
            "UpdateThreatModel",
            "ResumePentestJob",
        ],
    )],
};
