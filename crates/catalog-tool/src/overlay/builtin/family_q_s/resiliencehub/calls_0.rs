use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListApps",
        items: "appSummaries",
        identity: ResourceIdentity::Arn("appArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListResiliencyPolicies",
        items: "resiliencyPolicies",
        identity: ResourceIdentity::Arn("policyArn"),
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListAppAssessments",
        items: "assessmentSummaries",
        identity: ResourceIdentity::Arn("assessmentArn"),
        ..Inventory::LOWER_NEXT_REGION
    },
    Inventory {
        operation: "ListRecommendationTemplates",
        items: "recommendationTemplates",
        identity: ResourceIdentity::Arn("recommendationTemplateArn"),
        input: &[Input::Parent(
            "assessmentArn",
            "ListAppAssessments",
            "assessmentArn",
        )],
        tags: Some("tags"),
        ..Inventory::LOWER_NEXT_REGION
    },
];
