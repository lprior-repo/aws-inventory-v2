use super::super::construction::{Input, Inventory, arn};

pub(super) const CALLS: &[Inventory] = &[
    arn("ListApps", "appSummaries", "appArn").lower(),
    arn("ListResiliencyPolicies", "resiliencyPolicies", "policyArn")
        .lower()
        .tags("tags"),
    arn("ListAppAssessments", "assessmentSummaries", "assessmentArn").lower(),
    arn(
        "ListRecommendationTemplates",
        "recommendationTemplates",
        "recommendationTemplateArn",
    )
    .lower()
    .input(&[Input::Parent(
        "assessmentArn",
        "ListAppAssessments",
        "assessmentArn",
    )])
    .tags("tags"),
];
