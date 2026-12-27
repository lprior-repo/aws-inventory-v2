use super::super::construction::{Input, Inventory, correlated, key};

pub(super) const CALLS: &[Inventory] = &[
    key("DescribePatchGroups", "Mappings", &["PatchGroup"]),
    key(
        "ListComplianceSummaries",
        "ComplianceSummaryItems",
        &["ComplianceType"],
    ),
    key(
        "ListResourceComplianceSummaries",
        "ResourceComplianceSummaryItems",
        &["ComplianceType", "ResourceType", "ResourceId"],
    ),
    correlated(
        "ListAssociationVersions",
        "AssociationVersions",
        "AssociationId",
        &["AssociationVersion"],
    )
    .input(&[Input::Parent(
        "AssociationId",
        "ListAssociations",
        "AssociationId",
    )]),
];
