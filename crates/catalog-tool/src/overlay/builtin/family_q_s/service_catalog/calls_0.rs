use super::super::construction::{Input, Inventory, ResourceIdentity};

pub(super) const CALLS: &[Inventory] = &[
    Inventory {
        operation: "ListPortfolios",
        items: "PortfolioDetails",
        identity: ResourceIdentity::Arn("ARN"),
        ..Inventory::PAGE_NEXT_REGION
    },
    Inventory {
        operation: "ListTagOptions",
        items: "TagOptionDetails",
        identity: ResourceIdentity::Key(&["Id"]),
        ..Inventory::PAGE_REGION
    },
    Inventory {
        operation: "ListServiceActions",
        items: "ServiceActionSummaries",
        identity: ResourceIdentity::Key(&["Id"]),
        ..Inventory::PAGE_NEXT_REGION
    },
    Inventory {
        operation: "ListProvisionedProductPlans",
        items: "ProvisionedProductPlans",
        identity: ResourceIdentity::Key(&["PlanId"]),
        input: &[Input::Structure(
            "AccessLevelFilter",
            &[("Key", "Account"), ("Value", "self")],
        )],
        ..Inventory::PAGE_NEXT_REGION
    },
];
