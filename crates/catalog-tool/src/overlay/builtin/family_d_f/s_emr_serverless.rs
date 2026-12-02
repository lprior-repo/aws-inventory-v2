use super::support::{arn_paged, bound, queried, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-serverless",
        vec![
            queried(
                arn_paged("ListApplications", "applications", "arn", "nextToken")?,
                &["arn", "id", "name", "type", "state", "stateDetails"],
            )?,
            queried(
                bound(
                    arn_paged("ListJobRuns", "jobRuns", "arn", "nextToken")?,
                    &[("applicationId", "ListApplications", "id")],
                )?,
                &[
                    "arn",
                    "applicationId",
                    "id",
                    "name",
                    "executionRole",
                    "state",
                    "type",
                ],
            )?,
            queried(
                bound(
                    arn_paged("ListSessions", "sessions", "arn", "nextToken")?,
                    &[("applicationId", "ListApplications", "id")],
                )?,
                &[
                    "arn",
                    "applicationId",
                    "sessionId",
                    "name",
                    "executionRoleArn",
                    "state",
                ],
            )?,
        ],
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
