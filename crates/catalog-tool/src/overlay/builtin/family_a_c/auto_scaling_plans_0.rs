service_policy! { "auto-scaling-plans";
    calls plans [
        ("DescribeScalingPlans", project!(
                read("ScalingPlans", Identity::Key(vec![path("ScalingPlanName")?, path("ScalingPlanVersion")?]), Scope::Region, same_token("NextToken")?)?, ["ScalingPlanName", "ScalingPlanVersion"])),
    ]
    review {
        "CreateScalingPlan" => Requires(&["ScalingPlanName", "ApplicationSource", "ScalingInstructions"], "Creates a scaling plan."),
        "DeleteScalingPlan" => Requires(&["ScalingPlanName", "ScalingPlanVersion"], "Deletes the specified scaling plan. Deleting a scaling plan deletes the underlying ScalingInstruction for all of the scalable resources that are covered by the plan. If the plan has launched resources or has scaling activities in…"),
        "DescribeScalingPlanResources" => Requires(&["ScalingPlanName", "ScalingPlanVersion"], "Describes the scalable resources in the specified scaling plan."),
        "GetScalingPlanResourceForecastData" => Requires(&["ScalingPlanName", "ScalingPlanVersion", "ServiceNamespace", "ResourceId", "ScalableDimension", "ForecastDataType", "StartTime", "EndTime"], "Retrieves the forecast data for a scalable resource. Capacity forecasts are represented as predicted values, or data points, that are calculated using historical data points from a specified CloudWatch load metric. Data points…"),
        "UpdateScalingPlan" => Requires(&["ScalingPlanName", "ScalingPlanVersion"], "Updates the specified scaling plan. You cannot update a scaling plan if it is in the process of being created, updated, or deleted."),
    }
}
