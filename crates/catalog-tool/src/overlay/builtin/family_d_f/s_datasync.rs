use super::support::{inventory_rows, karn, reviewed, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "datasync",
        inventory_rows! {
            "ListAgents" => listed("Agents", karn("AgentArn"), tok2("NextToken", "NextToken"),
                &["AgentArn", "Name", "Status"]),
            "ListLocations" => listed("Locations", karn("LocationArn"), tok2("NextToken", "NextToken"),
                &["LocationArn"]),
            "ListTasks" => listed("Tasks", karn("TaskArn"), tok2("NextToken", "NextToken"),
                &["TaskArn", "Status", "Name"]),
            "ListTaskExecutions" => bound("TaskExecutions", karn("TaskExecutionArn"),
                tok2("NextToken", "NextToken"), &[("TaskArn", "ListTasks", "TaskArn")],
                &["TaskExecutionArn", "Status"]),
        }?,
        &[
            super::s_datasync_decisions_0::ENTRIES,
            super::s_datasync_decisions_1::ENTRIES,
        ],
        &[],
    )
}
