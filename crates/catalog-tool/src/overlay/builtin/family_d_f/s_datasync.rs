use super::support::{arn_paged, bound, queried, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "datasync",
        vec![
            queried(
                arn_paged("ListAgents", "Agents", "AgentArn", "NextToken")?,
                &["AgentArn", "Name", "Status"],
            )?,
            queried(
                arn_paged("ListLocations", "Locations", "LocationArn", "NextToken")?,
                &["LocationArn"],
            )?,
            queried(
                arn_paged("ListTasks", "Tasks", "TaskArn", "NextToken")?,
                &["TaskArn", "Status", "Name"],
            )?,
            queried(
                bound(
                    arn_paged(
                        "ListTaskExecutions",
                        "TaskExecutions",
                        "TaskExecutionArn",
                        "NextToken",
                    )?,
                    &[("TaskArn", "ListTasks", "TaskArn")],
                )?,
                &["TaskExecutionArn", "Status"],
            )?,
        ],
        &[
            super::s_datasync_decisions_0::ENTRIES,
            super::s_datasync_decisions_1::ENTRIES,
        ],
        &[],
    )
}
