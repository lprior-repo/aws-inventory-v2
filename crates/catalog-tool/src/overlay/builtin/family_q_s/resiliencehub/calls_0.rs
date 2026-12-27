use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::arn(
        "ListApps",
        "appSummaries",
        "appArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListResiliencyPolicies",
        "resiliencyPolicies",
        "policyArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .tags("tags"),
    Inventory::arn(
        "ListAppAssessments",
        "assessmentSummaries",
        "assessmentArn",
        Inventory::LOWER_NEXT_REGION,
    ),
    Inventory::arn(
        "ListRecommendationTemplates",
        "recommendationTemplates",
        "recommendationTemplateArn",
        Inventory::LOWER_NEXT_REGION,
    )
    .input(&[Input::Parent(
        "assessmentArn",
        "ListAppAssessments",
        "assessmentArn",
    )])
    .tags("tags"),
];
