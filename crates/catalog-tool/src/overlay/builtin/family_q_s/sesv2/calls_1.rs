use super::super::construction::Inventory;

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "ListReputationEntities",
        "ReputationEntities",
        &["ReputationEntityReference", "ReputationEntityType"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListCustomVerificationEmailTemplates",
        "CustomVerificationEmailTemplates",
        &["TemplateName"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListDeliverabilityTestReports",
        "DeliverabilityTestReports",
        &["ReportId"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListRecommendations",
        "Recommendations",
        &["ResourceArn", "Type"],
        Inventory::NEXT_REGION,
    ),
];
