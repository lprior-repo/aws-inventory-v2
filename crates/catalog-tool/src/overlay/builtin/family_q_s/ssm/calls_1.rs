use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "DescribePatchGroups",
        items: "Mappings",
        identity: ResourceIdentity::Key(&["PatchGroup"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListComplianceSummaries",
        items: "ComplianceSummaryItems",
        identity: ResourceIdentity::Key(&["ComplianceType"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListResourceComplianceSummaries",
        items: "ResourceComplianceSummaryItems",
        identity: ResourceIdentity::Key(&["ComplianceType", "ResourceType", "ResourceId"]),
        ..Inventory::NEXT_REGION
    },
    Inventory {
        operation: "ListAssociationVersions",
        items: "AssociationVersions",
        identity: ResourceIdentity::Correlated("AssociationId", &["AssociationVersion"]),
        input: &[Input::Parent(
            "AssociationId",
            "ListAssociations",
            "AssociationId",
        )],
        ..Inventory::NEXT_REGION
    },
];
