use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "BatchGetAgentSpaces",
            "Required selectors agentSpaceIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members agentSpaces, notFound. Pinned purpose: Retrieves information about one or more agent spaces.",
        ),
        (
            "BatchGetArtifactMetadata",
            "Required selectors agentSpaceId, artifactIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members artifactMetadataList. Pinned purpose: Retrieves metadata for one or more artifacts in an agent space.",
        ),
        (
            "BatchGetCodeReviewJobTasks",
            "Required selectors agentSpaceId, codeReviewJobTaskIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members codeReviewJobTasks, notFound. Pinned purpose: Retrieves information about one or more tasks within a code review job.",
        ),
        (
            "BatchGetCodeReviewJobs",
            "Required selectors codeReviewJobIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members codeReviewJobs, notFound. Pinned purpose: Retrieves information about one or more code review jobs in an agent space.",
        ),
        (
            "BatchGetCodeReviews",
            "Required selectors codeReviewIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members codeReviews, notFound. Pinned purpose: Retrieves information about one or more code reviews in an agent space.",
        ),
        (
            "BatchGetFindings",
            "Required selectors findingIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members findings, notFound. Pinned purpose: Retrieves information about one or more security findings in an agent space.",
        ),
        (
            "BatchGetPentestJobTasks",
            "Required selectors agentSpaceId, taskIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tasks, notFound. Pinned purpose: Retrieves information about one or more tasks within a pentest job.",
        ),
        (
            "BatchGetPentestJobs",
            "Required selectors pentestJobIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members pentestJobs, notFound. Pinned purpose: Retrieves information about one or more pentest jobs in an agent space.",
        ),
        (
            "BatchGetPentests",
            "Required selectors pentestIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members pentests, notFound. Pinned purpose: Retrieves information about one or more pentests in an agent space.",
        ),
        (
            "BatchGetSecurityRequirements",
            "Required selectors packId, securityRequirementNames are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members securityRequirements, errors. Pinned purpose: Batch retrieves security requirements from a pack.",
        ),
        (
            "BatchGetTargetDomains",
            "Required selectors targetDomainIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members targetDomains, notFound. Pinned purpose: Retrieves information about one or more target domains.",
        ),
        (
            "BatchGetThreatModelJobTasks",
            "Required selectors agentSpaceId, threatModelJobTaskIds are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threatModelJobTasks, notFound. Pinned purpose: Retrieves information about one or more tasks within a threat model job.",
        ),
        (
            "BatchGetThreatModelJobs",
            "Required selectors threatModelJobIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threatModelJobs, notFound. Pinned purpose: Retrieves information about one or more threat model jobs in an agent space.",
        ),
        (
            "BatchGetThreatModels",
            "Required selectors threatModelIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threatModels, notFound. Pinned purpose: Retrieves information about one or more threat models in an agent space.",
        ),
        (
            "BatchGetThreats",
            "Required selectors threatIds, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members threats, notFound. Pinned purpose: Retrieves information about one or more threats.",
        ),
        (
            "DescribePrivateConnection",
            "Required selectors privateConnectionName are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members name, type, status, resourceGatewayId, hostAddress, vpcId, resourceConfigurationId, certificateExpiryTime, dnsResolution, failureMessage, tags. Pinned purpose: Retrieves the details of a private connection.",
        ),
        (
            "GetApplication",
            "Required selectors applicationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members applicationId, domain, applicationName, idcConfiguration, roleArn, defaultKmsKeyId. Pinned purpose: Retrieves information about an application.",
        ),
        (
            "GetArtifact",
            "Required selectors agentSpaceId, artifactId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members agentSpaceId, artifactId, artifact, fileName, updatedAt. Pinned purpose: Retrieves an artifact from an agent space.",
        ),
        (
            "GetIntegration",
            "Required selectors integrationId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members integrationId, installationId, provider, providerType, displayName, kmsKeyId, targetUrl, siteUrl, webhookUrl, privateConnectionName. Pinned purpose: Retrieves information about an integration.",
        ),
        (
            "GetSecurityRequirementPack",
            "Required selectors packId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members packId, name, description, vendorName, managementType, status, importStatus, createdAt, updatedAt, kmsKeyId. Pinned purpose: Retrieves information about a security requirement pack.",
        ),
        (
            "InitiateProviderRegistration",
            "Required selectors provider are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members redirectTo, csrfState. Pinned purpose: Initiates the OAuth registration flow with a third-party provider. Returns a redirect URL and CSRF state token for completing the authorization.",
        ),
        (
            "ListActorMessages",
            "Required selectors agentSpaceId, pentestId, actorIdentifier are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members messages, nextToken. Pinned purpose: Returns a paginated list of the email MFA messages received for an actor at its server-generated email address, most recent first.",
        ),
        (
            "ListArtifacts",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members artifactSummaries, nextToken. Pinned purpose: Returns a paginated list of artifact summaries for the specified agent space.",
        ),
        (
            "ListCodeReviewJobTasks",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members codeReviewJobTaskSummaries, nextToken. Pinned purpose: Returns a paginated list of task summaries for the specified code review job, optionally filtered by step name or category.",
        ),
        (
            "ListCodeReviewJobsForCodeReview",
            "Required selectors codeReviewId, agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members codeReviewJobSummaries, nextToken. Pinned purpose: Returns a paginated list of code review job summaries for the specified code review configuration.",
        ),
        (
            "ListCodeReviews",
            "Required selectors agentSpaceId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members codeReviewSummaries, nextToken. Pinned purpose: Returns a paginated list of code review summaries for the specified agent space.",
        ),
    ],
    denied: &[(
        DenyReason::Mutating,
        &[
            "AddArtifact",
            "BatchCreateSecurityRequirements",
            "BatchDeleteCodeReviews",
            "BatchDeletePentests",
            "BatchDeleteSecurityRequirements",
            "BatchDeleteThreatModels",
            "BatchDisassociateFindingIssue",
            "BatchExportFindings",
            "BatchUpdateSecurityRequirements",
            "CreateAgentSpace",
            "CreateApplication",
            "CreateCodeReview",
            "CreateIntegration",
            "CreateMembership",
            "CreatePentest",
            "CreatePrivateConnection",
            "CreateSecurityRequirementPack",
            "CreateTargetDomain",
            "CreateThreat",
            "CreateThreatModel",
            "DeleteAgentSpace",
            "DeleteApplication",
            "DeleteArtifact",
            "DeleteIntegration",
            "DeleteMembership",
            "DeletePrivateConnection",
            "DeleteSecurityRequirementPack",
            "DeleteTargetDomain",
            "ImportSecurityRequirements",
        ],
    )],
};
