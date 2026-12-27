use super::super::construction::{Inventory, key};

pub(super) const CALLS: &[Inventory] = &[
    key(
        "ListReputationEntities",
        "ReputationEntities",
        &["ReputationEntityReference", "ReputationEntityType"],
    ),
    key(
        "ListCustomVerificationEmailTemplates",
        "CustomVerificationEmailTemplates",
        &["TemplateName"],
    ),
    key(
        "ListDeliverabilityTestReports",
        "DeliverabilityTestReports",
        &["ReportId"],
    ),
    key(
        "ListRecommendations",
        "Recommendations",
        &["ResourceArn", "Type"],
    ),
];
