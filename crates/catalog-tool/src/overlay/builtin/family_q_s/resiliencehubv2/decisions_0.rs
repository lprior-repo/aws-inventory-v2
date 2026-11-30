use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "GetDependencyInsights",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members overview, insights, status, createdAt, errorCode, errorMessage. Pinned purpose: Retrieves the dependency insights generated for a service. The response reports the current generation status; insights are populated once generation has completed. If generation failed, the response includes an error code, whose possible values are ",
        ),
        (
            "GetFailureModeFinding",
            "Required selectors findingId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members finding. Pinned purpose: Retrieves a finding by findingId.",
        ),
        (
            "GetPolicy",
            "Required selectors policyArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members policy. Pinned purpose: Retrieves a resilience policy by ARN.",
        ),
        (
            "GetService",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members service. Pinned purpose: Retrieves a service by ARN.",
        ),
        (
            "GetSystem",
            "Required selectors systemArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members system. Pinned purpose: Retrieves a system by ARN.",
        ),
        (
            "GetTest",
            "Required selectors testId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members test. Pinned purpose: Retrieves a test by ID.",
        ),
        (
            "GetTestRun",
            "Required selectors testRunId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members testRun. Pinned purpose: Retrieves a test run by ID, including its status, results, and the configuration snapshotted when the run started.",
        ),
        (
            "GetTestTemplate",
            "Required selectors testTemplateArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members testTemplate. Pinned purpose: Retrieves a resilience test template by ARN, including the parameters it accepts and the fault actions it runs.",
        ),
        (
            "GetUserJourney",
            "Required selectors systemArn, userJourneyId are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members userJourney. Pinned purpose: Retrieves a user journey.",
        ),
        (
            "ListAssertions",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members assertions, nextToken. Pinned purpose: Lists resilience assertions for a service.",
        ),
        (
            "ListFailureModeAssessments",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members assessmentSummaries, nextToken. Pinned purpose: Lists failure mode assessments.",
        ),
        (
            "ListFailureModeFindings",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members findingsSummary, nextToken. Pinned purpose: List findings.",
        ),
        (
            "ListInputSources",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members inputSourceSummaries, nextToken. Pinned purpose: Lists input sources for a service.",
        ),
        (
            "ListPolicyEvents",
            "Required selectors policyArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members events, nextToken. Pinned purpose: Lists events for a resilience policy, including services that started or stopped using it, changes to cross-account sharing, and deletion of the policy.",
        ),
        (
            "ListReports",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members reportGenerationResults, nextToken. Pinned request/ownership contract: List reports for a service, or all reports owned by the account if serviceArn is not provided.",
        ),
        (
            "ListResolvedTestRunTargetResources",
            "Required selectors testRunId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members resolvedTargetResources, nextToken. Pinned purpose: Lists the AWS resources that AWS Fault Injection Service (AWS FIS) resolved as targets for a test run.",
        ),
        (
            "ListResources",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members serviceFunctionId, serviceResources, nextToken. Pinned purpose: List resources.",
        ),
        (
            "ListServiceEvents",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members events, nextToken. Pinned purpose: Lists events for a service.",
        ),
        (
            "ListServiceFunctions",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members serviceFunctions, nextToken. Pinned purpose: Lists service functions for a service.",
        ),
        (
            "ListServiceTopologyEdges",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members serviceTopologyEdgeSummaries, nextToken. Pinned purpose: Lists topology edges for a service.",
        ),
        (
            "ListSystemEvents",
            "Required selectors systemArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members events, nextToken. Pinned purpose: Lists events for a system.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for a resource.",
        ),
        (
            "ListTestRunDependencies",
            "Required selectors testRunId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members dependencies, nextToken. Pinned purpose: Lists the dependencies that a test run blocked. Each dependency reflects the discovered classification captured when the run started, so results do not change if a dependency is reclassified after the run.",
        ),
        (
            "ListTestRunEvents",
            "Required selectors testRunId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members events, nextToken. Pinned purpose: Lists the events in a test run's timeline.",
        ),
        (
            "ListTestRunSourceEvents",
            "Required selectors testRunId, serviceArn, sourceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members testRunSourceEvents, nextToken. Pinned purpose: Lists the state-change events observed for a test run monitoring source. Events are returned for one source per call, in chronological order.",
        ),
        (
            "ListTestRunSources",
            "Required selectors testRunId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members testRunSources, nextToken. Pinned purpose: Lists the monitoring source snapshots captured for a test run, optionally filtered by type.",
        ),
        (
            "ListTestRuns",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members testRuns, nextToken. Pinned purpose: Lists the runs of a test, or all test runs for a service.",
        ),
        (
            "ListTestSources",
            "Required selectors testId, serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members testSources, nextToken. Pinned purpose: Lists the monitoring sources attached to a test, optionally filtered by type.",
        ),
        (
            "ListTests",
            "Required selectors serviceArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members tests, nextToken. Pinned purpose: Lists the tests configured for a service.",
        ),
        (
            "ListUserJourneys",
            "Required selectors systemArn are not caller account/Region context. Must bind the exact documented owning parent and preserve fan-out before enabling; no guessed identifier or partial filtered request is permitted. Response members userJourneySummaries, nextToken. Pinned purpose: Lists user journeys for a system.",
        ),
    ],
    denied: &[
        (
            DenyReason::Mutating,
            &[
                "CreateAssertion",
                "CreateInputSource",
                "CreatePolicy",
                "CreateReport",
                "CreateService",
                "CreateServiceFunction",
                "CreateServiceFunctionResources",
                "CreateSystem",
                "CreateTest",
                "CreateUserJourney",
                "DeleteAssertion",
                "DeleteInputSource",
                "DeletePolicy",
                "DeleteService",
                "DeleteServiceFunction",
                "DeleteServiceFunctionResources",
                "DeleteSystem",
                "DeleteTest",
                "DeleteTestSources",
                "DeleteUserJourney",
                "ImportApp",
                "ImportPolicy",
                "PutTestSources",
                "StartDependencyInsights",
            ],
        ),
        (DenyReason::ReferenceData, &["ListTestTemplates"]),
    ],
};
