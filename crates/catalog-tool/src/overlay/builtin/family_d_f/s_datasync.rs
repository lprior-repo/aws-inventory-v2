use super::support::{entries, karn, op, reviewed, tok2};
use crate::overlay::{NameError, ServiceOverlay};

pub(super) fn overlay() -> Result<ServiceOverlay, NameError> {
    reviewed(
        "datasync",
        entries(&[
            op(
                "ListAgents",
                "Agents",
                karn("AgentArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["AgentArn", "Name", "Status"]),
            op(
                "ListLocations",
                "Locations",
                karn("LocationArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["LocationArn"]),
            op(
                "ListTasks",
                "Tasks",
                karn("TaskArn"),
                tok2("NextToken", "NextToken"),
            )
            .query(&["TaskArn", "Status", "Name"]),
            op(
                "ListTaskExecutions",
                "TaskExecutions",
                karn("TaskExecutionArn"),
                tok2("NextToken", "NextToken"),
            )
            .bind(&[("TaskArn", "ListTasks", "TaskArn")])
            .query(&["TaskExecutionArn", "Status"]),
        ])?,
        &[
            super::s_datasync_decisions_0::ENTRIES,
            super::s_datasync_decisions_1::ENTRIES,
        ],
        &[],
    )
}
