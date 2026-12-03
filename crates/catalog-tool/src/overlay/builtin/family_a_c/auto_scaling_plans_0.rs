use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateScalingPlan",
            &[
                "ScalingPlanName",
                "ApplicationSource",
                "ScalingInstructions",
            ],
            "Creates a scaling plan.",
        ),
        reviewed_missing_binding(
            "DeleteScalingPlan",
            &["ScalingPlanName", "ScalingPlanVersion"],
            "Deletes the specified scaling plan. Deleting a scaling plan deletes the underlying ScalingInstruction for all of the scalable resources that are covered by the plan. If the plan has launched resources or has scaling activities in…",
        ),
        reviewed_missing_binding(
            "DescribeScalingPlanResources",
            &["ScalingPlanName", "ScalingPlanVersion"],
            "Describes the scalable resources in the specified scaling plan.",
        ),
        (
            "DescribeScalingPlans",
            OperationOverlay {
                queryable: vec![path("ScalingPlanName")?, path("ScalingPlanVersion")?],
                ..read(
                    "ScalingPlans",
                    Identity::Key(vec![path("ScalingPlanName")?, path("ScalingPlanVersion")?]),
                    Scope::Region,
                    token("NextToken", "NextToken")?,
                )?
            },
        ),
        reviewed_missing_binding(
            "GetScalingPlanResourceForecastData",
            &[
                "ScalingPlanName",
                "ScalingPlanVersion",
                "ServiceNamespace",
                "ResourceId",
                "ScalableDimension",
                "ForecastDataType",
                "StartTime",
                "EndTime",
            ],
            "Retrieves the forecast data for a scalable resource. Capacity forecasts are represented as predicted values, or data points, that are calculated using historical data points from a specified CloudWatch load metric. Data points…",
        ),
        reviewed_missing_binding(
            "UpdateScalingPlan",
            &["ScalingPlanName", "ScalingPlanVersion"],
            "Updates the specified scaling plan. You cannot update a scaling plan if it is in the process of being created, updated, or deleted.",
        ),
    ])
}
