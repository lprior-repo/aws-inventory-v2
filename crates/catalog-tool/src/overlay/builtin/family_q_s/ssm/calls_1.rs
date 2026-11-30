use super::super::construction::{Input, Inventory, ResourceIdentity};
use crate::overlay::Scope;

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "DescribePatchGroups",
        items: "Mappings",
        identity: ResourceIdentity::Key(&["PatchGroup"]),
        token: Some(("NextToken", "NextToken")),
        scope: Scope::Region,
        input: &[],
        tags: None,
        queryable: &[],
    },
    Inventory {
        operation: "ListComplianceSummaries",
        items: "ComplianceSummaryItems",
        identity: ResourceIdentity::Key(&["ComplianceType"]),
        token: Some(("NextToken", "NextToken")),
        scope: Scope::Region,
        input: &[],
        tags: None,
        queryable: &[],
    },
    Inventory {
        operation: "ListResourceComplianceSummaries",
        items: "ResourceComplianceSummaryItems",
        identity: ResourceIdentity::Key(&["ComplianceType", "ResourceType", "ResourceId"]),
        token: Some(("NextToken", "NextToken")),
        scope: Scope::Region,
        input: &[],
        tags: None,
        queryable: &[],
    },
    Inventory {
        operation: "ListAssociationVersions",
        items: "AssociationVersions",
        identity: ResourceIdentity::Correlated("AssociationId", &["AssociationVersion"]),
        token: Some(("NextToken", "NextToken")),
        scope: Scope::Region,
        input: &[Input::Parent(
            "AssociationId",
            "ListAssociations",
            "AssociationId",
        )],
        tags: None,
        queryable: &[],
    },
];
