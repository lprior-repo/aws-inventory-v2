use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListDashboards",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "dashboards",
                    Identity::Arn(path("arn")?),
                    Scope::Account,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListScheduledReports",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..read(
                    "scheduledReports",
                    Identity::Arn(path("arn")?),
                    Scope::Account,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

reviewed_deferrals! {
    "CreateDashboard" => Requires(&["name", "widgets"], "Creates a new dashboard that can contain multiple widgets displaying cost and usage data. You can add custom widgets or use predefined widgets, arranging them in your preferred layout."),
    "CreateScheduledReport" => Requires(&["scheduledReport"], "Creates a new scheduled report for a dashboard. A scheduled report automatically generates and delivers dashboard snapshots on a recurring schedule. Reports are delivered within 15 minutes of the scheduled delivery time."),
    "DeleteDashboard" => Requires(&["arn"], "Deletes a specified dashboard. This action cannot be undone."),
    "DeleteScheduledReport" => Requires(&["arn"], "Deletes a specified scheduled report. This is an irreversible operation."),
    "ExecuteScheduledReport" => Requires(&["arn"], "Triggers an immediate execution of a scheduled report, outside of its regular schedule. The scheduled report must be in ENABLED state. Calling this operation on a DISABLED scheduled report returns a ValidationException . If a…"),
    "GetDashboard" => Requires(&["arn"], "Retrieves the configuration and metadata of a specified dashboard, including its widgets and layout settings."),
    "GetResourcePolicy" => Requires(&["resourceArn"], "Retrieves the resource-based policy attached to a dashboard, showing sharing configurations and permissions."),
    "GetScheduledReport" => Requires(&["arn"], "Retrieves the configuration and metadata of a specified scheduled report."),
    "ListTagsForResource" => Requires(&["resourceArn"], "Returns a list of all tags associated with a specified dashboard resource."),
    "TagResource" => Requires(&["resourceArn", "resourceTags"], "Adds or updates tags for a specified dashboard resource."),
    "UntagResource" => Requires(&["resourceArn", "resourceTagKeys"], "Removes specified tags from a dashboard resource."),
    "UpdateDashboard" => Requires(&["arn", "name"], "Updates an existing dashboard's properties, including its name, description, and widget configurations."),
    "UpdateScheduledReport" => Requires(&["arn"], "Updates an existing scheduled report's properties, including its name, description, schedule configuration, and widget settings. Only the parameters included in the request are updated; all other properties remain unchanged."),
}
