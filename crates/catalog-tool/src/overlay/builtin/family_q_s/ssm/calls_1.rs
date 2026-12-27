use super::super::construction::{Input, Inventory};

pub(super) const CALLS: &[Inventory] = &[
    Inventory::key(
        "DescribePatchGroups",
        "Mappings",
        &["PatchGroup"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListComplianceSummaries",
        "ComplianceSummaryItems",
        &["ComplianceType"],
        Inventory::NEXT_REGION,
    ),
    Inventory::key(
        "ListResourceComplianceSummaries",
        "ResourceComplianceSummaryItems",
        &["ComplianceType", "ResourceType", "ResourceId"],
        Inventory::NEXT_REGION,
    ),
    Inventory::correlated(
        "ListAssociationVersions",
        "AssociationVersions",
        "AssociationId",
        &["AssociationVersion"],
        Inventory::NEXT_REGION,
    )
    .input(&[Input::Parent(
        "AssociationId",
        "ListAssociations",
        "AssociationId",
    )]),
];
