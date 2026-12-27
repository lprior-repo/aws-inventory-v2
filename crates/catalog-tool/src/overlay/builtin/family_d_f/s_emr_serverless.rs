use super::support::{arn, inventory_rows, next, reviewed_with_model_deferrals};
use crate::classes::DenyReason;
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(
        "emr-serverless",
        inventory_rows! {
            "ListApplications" => listed("applications", arn(), next(),
                &["arn", "id", "name", "type", "state", "stateDetails"]),
            "ListJobRuns" => bound("jobRuns", arn(), next(),
                &[("applicationId", "ListApplications", "id")],
                &["arn", "applicationId", "id", "name", "executionRole", "state", "type"]),
            "ListSessions" => bound("sessions", arn(), next(),
                &[("applicationId", "ListApplications", "id")],
                &["arn", "applicationId", "sessionId", "name", "executionRoleArn", "state"]),
        }?,
        &[super::s_emr_serverless_decisions_0::ENTRIES],
        &[("GetSessionEndpoint", DenyReason::Secret)],
        MODEL_DEFERRALS,
    )
}

super::super::lowering::model_deferrals! { pub(super),
    CancelJobRun, CreateApplication, DeleteApplication, GetApplication, GetDashboardForJobRun,
    GetJobRun, GetResourceDashboard, GetSession, ListTagsForResource, StartApplication, StartJobRun,
    StartSession, StopApplication, TagResource, TerminateSession, UntagResource, UpdateApplication,
}
