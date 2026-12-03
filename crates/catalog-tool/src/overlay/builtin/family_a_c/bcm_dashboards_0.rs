use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateDashboard",
            &["name", "widgets"],
            "Creates a new dashboard that can contain multiple widgets displaying cost and usage data. You can add custom widgets or use predefined widgets, arranging them in your preferred layout.",
        ),
        reviewed_missing_binding(
            "CreateScheduledReport",
            &["scheduledReport"],
            "Creates a new scheduled report for a dashboard. A scheduled report automatically generates and delivers dashboard snapshots on a recurring schedule. Reports are delivered within 15 minutes of the scheduled delivery time.",
        ),
        reviewed_missing_binding(
            "DeleteDashboard",
            &["arn"],
            "Deletes a specified dashboard. This action cannot be undone.",
        ),
        reviewed_missing_binding(
            "DeleteScheduledReport",
            &["arn"],
            "Deletes a specified scheduled report. This is an irreversible operation.",
        ),
        reviewed_missing_binding(
            "ExecuteScheduledReport",
            &["arn"],
            "Triggers an immediate execution of a scheduled report, outside of its regular schedule. The scheduled report must be in ENABLED state. Calling this operation on a DISABLED scheduled report returns a ValidationException . If a…",
        ),
        reviewed_missing_binding(
            "GetDashboard",
            &["arn"],
            "Retrieves the configuration and metadata of a specified dashboard, including its widgets and layout settings.",
        ),
        reviewed_missing_binding(
            "GetResourcePolicy",
            &["resourceArn"],
            "Retrieves the resource-based policy attached to a dashboard, showing sharing configurations and permissions.",
        ),
        reviewed_missing_binding(
            "GetScheduledReport",
            &["arn"],
            "Retrieves the configuration and metadata of a specified scheduled report.",
        ),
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
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Returns a list of all tags associated with a specified dashboard resource.",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "resourceTags"],
            "Adds or updates tags for a specified dashboard resource.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "resourceTagKeys"],
            "Removes specified tags from a dashboard resource.",
        ),
        reviewed_missing_binding(
            "UpdateDashboard",
            &["arn", "name"],
            "Updates an existing dashboard's properties, including its name, description, and widget configurations.",
        ),
        reviewed_missing_binding(
            "UpdateScheduledReport",
            &["arn"],
            "Updates an existing scheduled report's properties, including its name, description, schedule configuration, and widget settings. Only the parameters included in the request are updated; all other properties remain unchanged.",
        ),
    ])
}
