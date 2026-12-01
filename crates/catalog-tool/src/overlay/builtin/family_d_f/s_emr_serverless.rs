use super::support::{arn, bound, inventory, queried, reviewed_with_model_deferrals, token};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-serverless",
        vec![
            queried(
                inventory(
                    "ListApplications",
                    "applications",
                    arn("arn")?,
                    token("nextToken", "nextToken")?,
                )?,
                &["arn", "id", "name", "type", "state", "stateDetails"],
            )?,
            queried(
                bound(
                    inventory(
                        "ListJobRuns",
                        "jobRuns",
                        arn("arn")?,
                        token("nextToken", "nextToken")?,
                    )?,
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
                    inventory(
                        "ListSessions",
                        "sessions",
                        arn("arn")?,
                        token("nextToken", "nextToken")?,
                    )?,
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
