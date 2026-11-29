use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "AddWorkload",
            deferred_missing_binding(
                &[
                    "ResourceGroupName",
                    "ComponentName",
                    "WorkloadConfiguration",
                ],
                "Adds a workload to a component. Each component can have at most five workloads.",
            ),
        ),
        (
            "CreateApplication",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ApplicationInfo; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Adds an application that is created from a resource group.",
            ),
        ),
        (
            "CreateComponent",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName", "ResourceList"],
                "Creates a custom component by grouping similar standalone instances to monitor.",
            ),
        ),
        (
            "CreateLogPattern",
            deferred_missing_binding(
                &[
                    "ResourceGroupName",
                    "PatternSetName",
                    "PatternName",
                    "Pattern",
                    "Rank",
                ],
                "Adds an log pattern to a LogPatternSet .",
            ),
        ),
        (
            "DeleteApplication",
            deferred_missing_binding(
                &["ResourceGroupName"],
                "Removes the specified application from monitoring. Does not delete the application.",
            ),
        ),
        (
            "DeleteComponent",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName"],
                "Ungroups a custom component. When you ungroup custom components, all applicable monitors that are set up for the component are removed and the instances revert to their standalone status.",
            ),
        ),
        (
            "DeleteLogPattern",
            deferred_missing_binding(
                &["ResourceGroupName", "PatternSetName", "PatternName"],
                "Removes the specified log pattern from a LogPatternSet .",
            ),
        ),
        (
            "DescribeApplication",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("ResourceGroupName")?,
                    Binding::From {
                        operation: name("ListApplications")?,
                        path: path("ResourceGroupName")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("ResourceGroupName")?],
                ..read(
                    "ApplicationInfo",
                    Identity::Key(vec![path("ResourceGroupName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "DescribeComponent",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName"],
                "Describes a component and lists the resources that are grouped together in a component.",
            ),
        ),
        (
            "DescribeComponentConfiguration",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName"],
                "Describes the monitoring configuration of the component.",
            ),
        ),
        (
            "DescribeComponentConfigurationRecommendation",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName", "Tier"],
                "Describes the recommended monitoring configuration of the component.",
            ),
        ),
        (
            "DescribeLogPattern",
            deferred_missing_binding(
                &["ResourceGroupName", "PatternSetName", "PatternName"],
                "Describe a specific log pattern from a LogPatternSet .",
            ),
        ),
        (
            "DescribeObservation",
            deferred_missing_binding(
                &["ObservationId"],
                "Describes an anomaly or error with the application.",
            ),
        ),
        (
            "DescribeProblem",
            deferred_missing_binding(&["ProblemId"], "Describes an application problem."),
        ),
        (
            "DescribeProblemObservations",
            deferred_missing_binding(
                &["ProblemId"],
                "Describes the anomalies or errors associated with the problem.",
            ),
        ),
        (
            "DescribeWorkload",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName", "WorkloadId"],
                "Describes a workload and its configuration.",
            ),
        ),
        (
            "ListApplications",
            OperationOverlay {
                queryable: vec![path("ResourceGroupName")?],
                ..read(
                    "ApplicationInfoList",
                    Identity::Key(vec![path("ResourceGroupName")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        (
            "ListComponents",
            deferred_missing_binding(
                &["ResourceGroupName"],
                "Lists the auto-grouped, standalone, and custom components of the application.",
            ),
        ),
        (
            "ListConfigurationHistory",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is EventList; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the INFO, WARN, and ERROR events for periodic configuration updates performed by Application Insights. Examples of events represented are: INFO: creating a new alarm or updating an alarm threshold. WARN: alarm not created…",
            ),
        ),
        (
            "ListLogPatternSets",
            deferred_missing_binding(
                &["ResourceGroupName"],
                "Lists the log pattern sets in the specific application.",
            ),
        ),
        (
            "ListLogPatterns",
            deferred_missing_binding(
                &["ResourceGroupName"],
                "Lists the log patterns in the specific log LogPatternSet .",
            ),
        ),
        (
            "ListProblems",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is ProblemList, ResourceGroupName, AccountId; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Lists the problems with your application.",
            ),
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Retrieve a list of the tags (keys and values) that are associated with a specified application. A tag is a label that you optionally define and associate with an application. Each tag consists of a required tag key and an…",
            ),
        ),
        (
            "ListWorkloads",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName"],
                "Lists the workloads that are configured on a given component.",
            ),
        ),
        (
            "RemoveWorkload",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName", "WorkloadId"],
                "Remove workload from a component.",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "Tags"],
                "Add one or more tags (keys and values) to a specified application. A tag is a label that you optionally define and associate with an application. Tags can help you categorize and manage application in different ways, such as by…",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceARN", "TagKeys"],
                "Remove one or more tags (keys and values) from a specified application.",
            ),
        ),
        (
            "UpdateApplication",
            deferred_missing_binding(&["ResourceGroupName"], "Updates the application."),
        ),
        (
            "UpdateComponent",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName"],
                "Updates the custom component name and/or the list of resources that make up the component.",
            ),
        ),
        (
            "UpdateComponentConfiguration",
            deferred_missing_binding(
                &["ResourceGroupName", "ComponentName"],
                "Updates the monitoring configurations for the component. The configuration input parameter is an escaped JSON of the configuration and should match the schema of what is returned by DescribeComponentConfigurationRecommendation .",
            ),
        ),
        (
            "UpdateLogPattern",
            deferred_missing_binding(
                &["ResourceGroupName", "PatternSetName", "PatternName"],
                "Adds a log pattern to a LogPatternSet .",
            ),
        ),
        (
            "UpdateProblem",
            deferred_missing_binding(
                &["ProblemId"],
                "Updates the visibility of the problem or specifies the problem as RESOLVED .",
            ),
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![(
        "UpdateWorkload",
        deferred_missing_binding(
            &[
                "ResourceGroupName",
                "ComponentName",
                "WorkloadConfiguration",
            ],
            "Adds a workload to a component. Each component can have at most five workloads.",
        ),
    )])
}
