use super::super::construction::{Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListReputationEntities",
        items: "ReputationEntities",
        identity: ResourceIdentity::Key(&["ReputationEntityReference", "ReputationEntityType"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListCustomVerificationEmailTemplates",
        items: "CustomVerificationEmailTemplates",
        identity: ResourceIdentity::Key(&["TemplateName"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListDeliverabilityTestReports",
        items: "DeliverabilityTestReports",
        identity: ResourceIdentity::Key(&["ReportId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListRecommendations",
        items: "Recommendations",
        identity: ResourceIdentity::Key(&["ResourceArn", "Type"]),
        ..Inventory::NEXT_REGION
    },
];
