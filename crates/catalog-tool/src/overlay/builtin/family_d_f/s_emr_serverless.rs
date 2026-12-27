use super::support::{Review, arn, inventory_rows, next};

service_policy! {
    "emr-serverless", inventory_rows! {
        "ListApplications" => listed("applications", arn(), next(),
            &["arn", "id", "name", "type", "state", "stateDetails"]),
        "ListJobRuns" => bound("jobRuns", arn(), next(),
            &[("applicationId", "ListApplications", "id")],
            &["arn", "applicationId", "id", "name", "executionRole", "state", "type"]),
        "ListSessions" => bound("sessions", arn(), next(),
            &[("applicationId", "ListApplications", "id")],
            &["arn", "applicationId", "sessionId", "name", "executionRoleArn", "state"]),
    }?;
    defer {
        ListJobRunAttempts => Review::Exact("Selected arn identifies the job run, not an individual attempt; attempt is an integer. Current selected string identity cannot encode the distinct (job ARN, attempt number) key without collapsing attempts."),
    }
    deny {
        GetSessionEndpoint => Secret,
    }
    model: MODEL_DEFERRALS;
}

super::super::lowering::model_deferrals! { pub(super),
    CancelJobRun, CreateApplication, DeleteApplication, GetApplication, GetDashboardForJobRun,
    GetJobRun, GetResourceDashboard, GetSession, ListTagsForResource, StartApplication, StartJobRun,
    StartSession, StopApplication, TagResource, TerminateSession, UntagResource, UpdateApplication,
}
