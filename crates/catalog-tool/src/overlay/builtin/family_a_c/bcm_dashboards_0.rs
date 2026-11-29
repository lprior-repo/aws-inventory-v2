use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateDashboard",
            deferred_missing_binding(
                &["name", "widgets"],
                "Creates a new dashboard that can contain multiple widgets displaying cost and usage data. You can add custom widgets or use predefined widgets, arranging them in your preferred layout.",
            ),
        ),
        (
            "CreateScheduledReport",
            deferred_missing_binding(
                &["scheduledReport"],
                "Creates a new scheduled report for a dashboard. A scheduled report automatically generates and delivers dashboard snapshots on a recurring schedule. Reports are delivered within 15 minutes of the scheduled delivery time.",
            ),
        ),
        (
            "DeleteDashboard",
            deferred_missing_binding(
                &["arn"],
                "Deletes a specified dashboard. This action cannot be undone.",
            ),
        ),
        (
            "DeleteScheduledReport",
            deferred_missing_binding(
                &["arn"],
                "Deletes a specified scheduled report. This is an irreversible operation.",
            ),
        ),
        (
            "ExecuteScheduledReport",
            deferred_missing_binding(
                &["arn"],
                "Triggers an immediate execution of a scheduled report, outside of its regular schedule. The scheduled report must be in ENABLED state. Calling this operation on a DISABLED scheduled report returns a ValidationException . If a…",
            ),
        ),
        (
            "GetDashboard",
            deferred_missing_binding(
                &["arn"],
                "Retrieves the configuration and metadata of a specified dashboard, including its widgets and layout settings.",
            ),
        ),
        (
            "GetResourcePolicy",
            deferred_missing_binding(
                &["resourceArn"],
                "Retrieves the resource-based policy attached to a dashboard, showing sharing configurations and permissions.",
            ),
        ),
        (
            "GetScheduledReport",
            deferred_missing_binding(
                &["arn"],
                "Retrieves the configuration and metadata of a specified scheduled report.",
            ),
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
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["resourceArn"],
                "Returns a list of all tags associated with a specified dashboard resource.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["resourceArn", "resourceTags"],
                "Adds or updates tags for a specified dashboard resource.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["resourceArn", "resourceTagKeys"],
                "Removes specified tags from a dashboard resource.",
            ),
        ),
        (
            "UpdateDashboard",
            deferred_missing_binding(
                &["arn", "name"],
                "Updates an existing dashboard's properties, including its name, description, and widget configurations.",
            ),
        ),
        (
            "UpdateScheduledReport",
            deferred_missing_binding(
                &["arn"],
                "Updates an existing scheduled report's properties, including its name, description, schedule configuration, and widget settings. Only the parameters included in the request are updated; all other properties remain unchanged.",
            ),
        ),
    ])
}
