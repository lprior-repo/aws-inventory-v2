use super::support::{inventory_rows, karn, next_token, reviewed};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "datasync",
        inventory_rows! {
            "ListAgents" => listed("Agents", karn("AgentArn"), next_token(),
                &["AgentArn", "Name", "Status"]),
            "ListLocations" => listed("Locations", karn("LocationArn"), next_token(),
                &["LocationArn"]),
            "ListTasks" => listed("Tasks", karn("TaskArn"), next_token(),
                &["TaskArn", "Status", "Name"]),
            "ListTaskExecutions" => bound("TaskExecutions", karn("TaskExecutionArn"),
                next_token(), &[("TaskArn", "ListTasks", "TaskArn")],
                &["TaskExecutionArn", "Status"]),
        }?,
        &[
            super::s_datasync_decisions_0::ENTRIES,
            super::s_datasync_decisions_1::ENTRIES,
        ],
        &[],
    )
}
