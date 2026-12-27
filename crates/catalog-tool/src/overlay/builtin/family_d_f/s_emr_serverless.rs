use super::support::{entries, karn, op, reviewed_with_model_deferrals, tok};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-serverless",
        entries(&[
            op(
                "ListApplications",
                "applications",
                karn("arn"),
                tok("nextToken"),
            )
            .query(&["arn", "id", "name", "type", "state", "stateDetails"]),
            op("ListJobRuns", "jobRuns", karn("arn"), tok("nextToken"))
                .bind(&[("applicationId", "ListApplications", "id")])
                .query(&[
                    "arn",
                    "applicationId",
                    "id",
                    "name",
                    "executionRole",
                    "state",
                    "type",
                ]),
            op("ListSessions", "sessions", karn("arn"), tok("nextToken"))
                .bind(&[("applicationId", "ListApplications", "id")])
                .query(&[
                    "arn",
                    "applicationId",
                    "sessionId",
                    "name",
                    "executionRoleArn",
                    "state",
                ]),
        ])?,
        &[super::s_emr_serverless_decisions_0::ENTRIES],
        &[("GetSessionEndpoint", DenyReason::Secret)],
        MODEL_DEFERRALS,
    )
}

// Explicit deferrals; use the pinned model only to render their diagnostics.
pub(super) const MODEL_DEFERRALS: &[&str] = &[
    "CancelJobRun",
    "CreateApplication",
    "DeleteApplication",
    "GetApplication",
    "GetDashboardForJobRun",
    "GetJobRun",
    "GetResourceDashboard",
    "GetSession",
    "ListTagsForResource",
    "StartApplication",
    "StartJobRun",
    "StartSession",
    "StopApplication",
    "TagResource",
    "TerminateSession",
    "UntagResource",
    "UpdateApplication",
];
