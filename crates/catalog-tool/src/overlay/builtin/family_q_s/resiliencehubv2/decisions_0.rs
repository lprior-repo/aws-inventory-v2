use super::super::construction::Decisions;
use crate::classes::DenyReason;

pub(super) const DECISIONS: Decisions = Decisions {
    deferred: &[
        (
            "ListReports",
            "The optional-input response does not establish an immutable locally scoped owned-resource identity. Response members reportGenerationResults, nextToken. Pinned request/ownership contract: List reports for a service, or all reports owned by the account if serviceArn is not provided.",
        ),
        (
            "ListResources",
            "resourceIdentifier is unique only within serviceFunctionId and that field is response-level, so items have no unique identity.",
        ),
        (
            "ListTagsForResource",
            "Tag-only observation must join the originating resource identity with complete-snapshot semantics, not be persisted as a separate resource. Required request members: resourceArn. Pinned purpose: Lists the tags for a resource.",
        ),
        (
            "ListTestSources",
            "TestSourceSummary carries no required identity field (successCriteriaAlarm and observabilityAlarm are both optional), so items have no unique identity.",
        ),
        (
            "ListUserJourneys",
            "Required systemArn would bind to ListSystems.systemArn, which is optional in SystemSummary; no guaranteed parent binding exists.",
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
