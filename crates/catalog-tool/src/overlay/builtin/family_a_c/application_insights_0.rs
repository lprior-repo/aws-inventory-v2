use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "DescribeApplication",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: from_binding("ResourceGroupName", "ListApplications", "ResourceGroupName")?,
                queryable: vec![path("ResourceGroupName")?],
                ..read(
                    "ApplicationInfo",
                    Identity::Key(vec![path("ResourceGroupName")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        key_listing(
            "ListApplications",
            "ApplicationInfoList",
            "ResourceGroupName",
            "NextToken",
        )?,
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

reviewed_deferrals! {
    "AddWorkload" => Requires(&["ResourceGroupName", "ComponentName", "WorkloadConfiguration"], "Adds a workload to a component. Each component can have at most five workloads."),
    "CreateApplication" => Output("ApplicationInfo", "Adds an application that is created from a resource group."),
    "CreateComponent" => Requires(&["ResourceGroupName", "ComponentName", "ResourceList"], "Creates a custom component by grouping similar standalone instances to monitor."),
    "CreateLogPattern" => Requires(&["ResourceGroupName", "PatternSetName", "PatternName", "Pattern", "Rank"], "Adds an log pattern to a LogPatternSet ."),
    "DeleteApplication" => Requires(&["ResourceGroupName"], "Removes the specified application from monitoring. Does not delete the application."),
    "DeleteComponent" => Requires(&["ResourceGroupName", "ComponentName"], "Ungroups a custom component. When you ungroup custom components, all applicable monitors that are set up for the component are removed and the instances revert to their standalone status."),
    "DeleteLogPattern" => Requires(&["ResourceGroupName", "PatternSetName", "PatternName"], "Removes the specified log pattern from a LogPatternSet ."),
    "DescribeComponent" => Requires(&["ResourceGroupName", "ComponentName"], "Describes a component and lists the resources that are grouped together in a component."),
    "DescribeComponentConfiguration" => Requires(&["ResourceGroupName", "ComponentName"], "Describes the monitoring configuration of the component."),
    "DescribeComponentConfigurationRecommendation" => Requires(&["ResourceGroupName", "ComponentName", "Tier"], "Describes the recommended monitoring configuration of the component."),
    "DescribeLogPattern" => Requires(&["ResourceGroupName", "PatternSetName", "PatternName"], "Describe a specific log pattern from a LogPatternSet ."),
    "DescribeObservation" => Requires(&["ObservationId"], "Describes an anomaly or error with the application."),
    "DescribeProblem" => Requires(&["ProblemId"], "Describes an application problem."),
    "DescribeProblemObservations" => Requires(&["ProblemId"], "Describes the anomalies or errors associated with the problem."),
    "DescribeWorkload" => Requires(&["ResourceGroupName", "ComponentName", "WorkloadId"], "Describes a workload and its configuration."),
    "ListComponents" => Requires(&["ResourceGroupName"], "Lists the auto-grouped, standalone, and custom components of the application."),
    "ListConfigurationHistory" => Output("EventList", "Lists the INFO, WARN, and ERROR events for periodic configuration updates performed by Application Insights. Examples of events represented are: INFO: creating a new alarm or updating an alarm threshold. WARN: alarm not created…"),
    "ListLogPatternSets" => Requires(&["ResourceGroupName"], "Lists the log pattern sets in the specific application."),
    "ListLogPatterns" => Requires(&["ResourceGroupName"], "Lists the log patterns in the specific log LogPatternSet ."),
    "ListProblems" => Output("ProblemList, ResourceGroupName, AccountId", "Lists the problems with your application."),
    "ListTagsForResource" => Requires(&["ResourceARN"], "Retrieve a list of the tags (keys and values) that are associated with a specified application. A tag is a label that you optionally define and associate with an application. Each tag consists of a required tag key and an…"),
    "ListWorkloads" => Requires(&["ResourceGroupName", "ComponentName"], "Lists the workloads that are configured on a given component."),
    "RemoveWorkload" => Requires(&["ResourceGroupName", "ComponentName", "WorkloadId"], "Remove workload from a component."),
    "TagResource" => Requires(&["ResourceARN", "Tags"], "Add one or more tags (keys and values) to a specified application. A tag is a label that you optionally define and associate with an application. Tags can help you categorize and manage application in different ways, such as by…"),
    "UntagResource" => Requires(&["ResourceARN", "TagKeys"], "Remove one or more tags (keys and values) from a specified application."),
    "UpdateApplication" => Requires(&["ResourceGroupName"], "Updates the application."),
    "UpdateComponent" => Requires(&["ResourceGroupName", "ComponentName"], "Updates the custom component name and/or the list of resources that make up the component."),
    "UpdateComponentConfiguration" => Requires(&["ResourceGroupName", "ComponentName"], "Updates the monitoring configurations for the component. The configuration input parameter is an escaped JSON of the configuration and should match the schema of what is returned by DescribeComponentConfigurationRecommendation ."),
    "UpdateLogPattern" => Requires(&["ResourceGroupName", "PatternSetName", "PatternName"], "Adds a log pattern to a LogPatternSet ."),
    "UpdateProblem" => Requires(&["ProblemId"], "Updates the visibility of the problem or specifies the problem as RESOLVED ."),
}
